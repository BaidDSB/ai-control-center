//! MODULE: src/ui/views/setup_paths.rs
//! OWNS: Setup page for global Paths, Router, API Network, Frontend, and Plus Services/Scripts.
//! DEPENDS_ON: app::{AppAction, AppState}, config, eframe::egui, ui::kit
//! INVARIANTS: Edits `state.cfg` directly; persistence happens only via `AppAction::SaveConfig`.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::ui::kit::{
    Palette, elevated_card_frame, path_picker_row, pick_json_file, property_row,
    section_disclosure, strip_button,
};
use eframe::egui::{self, RichText, Ui};

#[cfg(feature = "plus")]
use crate::config::{CompanionService, QuickScript};
#[cfg(feature = "plus")]
use crate::ui::kit::{MiniIcon, capsule_switch, mini_icon_button, pick_script_file};

/// Renders the `Setup: Paths & UI` workspace page.
pub fn draw_setup_paths(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        if strip_button(ui, pal, "<- Back to Main", false).clicked() {
            actions.push(AppAction::SetPage(AppPage::Dashboard));
        }
        ui.label(RichText::new("Setup: Paths, Network & Frontend").size(16.0).strong().color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.has_unsaved_changes() && strip_button(ui, pal, "\u{2022} Save Changes", true).clicked() {
                actions.push(AppAction::SaveConfig);
            }
            if strip_button(ui, pal, "Rescan Models", false).clicked() {
                actions.push(AppAction::RescanModels);
            }
        });
    });
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("setup_paths_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            section_disclosure(ui, pal, "sp_dirs", "Model & Engine Directories", None, true, |ui| {
                if path_picker_row(ui, pal, "Models Directory", &mut state.cfg.paths.models_dir, true) {
                    actions.push(AppAction::RescanModels);
                }
                path_picker_row(ui, pal, "mmproj Directory", &mut state.cfg.paths.mmproj_dir, true);
                path_picker_row(ui, pal, "MTP / Draft Directory", &mut state.cfg.paths.mtp_dir, true);
                path_picker_row(ui, pal, "Default Engines Dir", &mut state.cfg.paths.engines_dir, true);
            });
            ui.add_space(6.0);

            section_disclosure(ui, pal, "sp_router", "Router, API Bind & Integrations", None, true, |ui| {
                path_picker_row(ui, pal, "llama-swap Exe", &mut state.cfg.paths.llama_swap_exe, false);
                property_row(ui, pal, "llama-swap YAML", "Relative to config folder or absolute.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.paths.llama_swap_yaml).desired_width(240.0));
                });
                property_row(ui, pal, "models.ini Path", "Output path for native llama.cpp router.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.paths.router_ini).desired_width(240.0));
                });
                property_row(ui, pal, "API Host", "Bind host for router & OpenAI endpoint.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.network.server_host).desired_width(150.0));
                });
                property_row(ui, pal, "API Port", "Primary OpenAI-compatible router port.", "", |ui| {
                    ui.add(egui::DragValue::new(&mut state.cfg.network.server_port).range(1..=65535));
                });
                property_row(ui, pal, "help.md Path", "Markdown notes shown in Help drawer.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.paths.help_md).desired_width(240.0));
                });
                property_row(ui, pal, "OpenCode Config", "Optional custom path to opencode.json.", "", |ui| {
                    if ui.button("Pick...").clicked()
                        && let Some(p) =
                            pick_json_file("Select opencode.json", Some(&state.cfg.paths.opencode_config))
                    {
                        state.cfg.paths.opencode_config = p.to_string_lossy().into_owned();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut state.cfg.paths.opencode_config)
                            .hint_text("Auto: ~/.config/opencode/opencode.json")
                            .desired_width(220.0),
                    );
                });
            });
            ui.add_space(6.0);

            section_disclosure(ui, pal, "sp_frontend", "Chat Frontend Launcher", None, true, |ui| {
                property_row(ui, pal, "Frontend Name", "Label shown on header button.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.frontend.name).desired_width(180.0));
                });
                path_picker_row(ui, pal, "Executable", &mut state.cfg.frontend.exe, false);
                path_picker_row(ui, pal, "Working Directory", &mut state.cfg.frontend.work_dir, true);
                property_row(ui, pal, "CLI Arguments", "Supports {port} token.", "", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.cfg.frontend.args)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(240.0),
                    );
                });
                property_row(ui, pal, "Port", "Local web UI port.", "", |ui| {
                    ui.add(egui::DragValue::new(&mut state.cfg.frontend.port).range(1..=65535));
                });
                property_row(ui, pal, "Browser URL", "Opened by Open UI button ({port} supported).", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.cfg.frontend.url).desired_width(240.0));
                });
            });

            #[cfg(feature = "plus")]
            {
                ui.add_space(6.0);
                draw_plus_services_section(ui, state, pal);
            }

            ui.add_space(8.0);
            elevated_card_frame(pal).show(ui, |ui| {
                ui.label(
                    RichText::new(format!("Active config directory: {}", state.config_dir.display()))
                        .size(11.5)
                        .color(pal.text_muted),
                );
            });
        });
}

#[cfg(feature = "plus")]
fn draw_plus_services_section(ui: &mut Ui, state: &mut AppState, pal: &Palette) {
    section_disclosure(ui, pal, "sp_plus_mcpo", "Plus: mcpo, Companion Services & Scripts", None, false, |ui| {
        property_row(ui, pal, "Enable mcpo", "Expose mcpo toggle in Services popover.", "", |ui| {
            capsule_switch(ui, pal, &mut state.cfg.plus.enable_mcpo);
        });
        if state.cfg.plus.enable_mcpo {
            path_picker_row(ui, pal, "mcpo Executable", &mut state.cfg.plus.mcpo_exe, false);
            property_row(ui, pal, "mcpo Port", "", "", |ui| {
                ui.add(egui::DragValue::new(&mut state.cfg.plus.mcpo_port).range(1..=65535));
            });
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Companion Services").strong().size(12.0));
            if strip_button(ui, pal, "+ Add Service", false).clicked() {
                state.cfg.plus.companion_services.push(CompanionService {
                    name: format!("Service {}", state.cfg.plus.companion_services.len() + 1),
                    ..CompanionService::default()
                });
            }
        });
        let mut del_svc: Option<usize> = None;
        for (idx, svc) in state.cfg.plus.companion_services.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                capsule_switch(ui, pal, &mut svc.enabled);
                ui.add(egui::TextEdit::singleline(&mut svc.name).hint_text("Name").desired_width(110.0));
                ui.add(egui::DragValue::new(&mut svc.check_port).prefix("Port "));
                ui.add(
                    egui::TextEdit::singleline(&mut svc.check_process)
                        .hint_text("Process exe")
                        .desired_width(105.0),
                );
                if mini_icon_button(ui, pal, MiniIcon::Trash, "Delete service", true).clicked() {
                    del_svc = Some(idx);
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut svc.start_cmd)
                        .hint_text("Start script path")
                        .desired_width(210.0),
                );
                if ui.button("Start...").clicked()
                    && let Some(p) = pick_script_file("Start Script", Some(&svc.start_cmd))
                {
                    svc.start_cmd = p.to_string_lossy().into_owned();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut svc.stop_cmd)
                        .hint_text("Stop script path")
                        .desired_width(210.0),
                );
                if ui.button("Stop...").clicked()
                    && let Some(p) = pick_script_file("Stop Script", Some(&svc.stop_cmd))
                {
                    svc.stop_cmd = p.to_string_lossy().into_owned();
                }
            });
        }
        if let Some(idx) = del_svc {
            state.cfg.plus.companion_services.remove(idx);
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Quick Scripts (Tools Popover)").strong().size(12.0));
            if strip_button(ui, pal, "+ Add Script", false).clicked() {
                state.cfg.plus.quick_scripts.push(QuickScript {
                    label: format!("Script {}", state.cfg.plus.quick_scripts.len() + 1),
                    path: String::new(),
                });
            }
        });
        let mut del_sc: Option<usize> = None;
        for (idx, sc) in state.cfg.plus.quick_scripts.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut sc.label).hint_text("Label").desired_width(130.0));
                ui.add(egui::TextEdit::singleline(&mut sc.path).hint_text("Script path").desired_width(280.0));
                if ui.button("Pick...").clicked()
                    && let Some(p) = pick_script_file("Quick Script", Some(&sc.path))
                {
                    sc.path = p.to_string_lossy().into_owned();
                }
                if mini_icon_button(ui, pal, MiniIcon::Trash, "Delete script", true).clicked() {
                    del_sc = Some(idx);
                }
            });
        }
        if let Some(idx) = del_sc {
            state.cfg.plus.quick_scripts.remove(idx);
        }
    });
}