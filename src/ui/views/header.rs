//! MODULE: src/ui/views/header.rs
//! OWNS: Top Bar Strip 1 (nav toggle, branding, launch/stop hero controls, Plus popovers, Save/Edit/Drawer).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit, ui::views::header_telemetry
//! INVARIANTS: Zero direct process/disk calls; pushes every action into `actions: &mut Vec<AppAction>`.
//! TESTS: tests/arch_guards.rs

use super::header_telemetry::draw_telemetry_strip;
use crate::app::{AppAction, AppState};
use crate::config::{RoutingMode, UiStyle};
use crate::ui::kit::{
    MiniIcon, Palette, hero_button, mini_icon_button, pill_badge, strip_button,
};
use eframe::egui::{self, RichText, Ui};

#[cfg(feature = "plus")]
use crate::ui::kit::{elevated_card_frame, status_dot_pill};

/// Renders the two-strip top bar (Strip 1: controls, Strip 2: live telemetry + Plus LAN strip).
pub fn draw_header(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    draw_control_strip(ui, state, pal, actions);
    ui.add_space(4.0);
    draw_telemetry_strip(ui, state, pal, actions);
}

fn draw_control_strip(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        if mini_icon_button(ui, pal, MiniIcon::Hamburger, "Navigation menu", false).clicked() {
            actions.push(AppAction::ToggleNav);
        }

        ui.label(
            RichText::new(state.effective_title())
                .size(14.5)
                .strong()
                .color(pal.text_primary),
        );
        pill_badge(
            ui,
            pal,
            &format!("{} {}", state.patch.tier_name(), state.patch.effective_version()),
            pal.accent,
        );

        ui.separator();

        // Primary backend hero action
        let is_swap_live = state.procs.backend
            && state
                .running
                .backend
                .as_ref()
                .is_some_and(|b| b.routing_mode == RoutingMode::LlamaSwap.as_str());

        if state.procs.backend {
            if hero_button(ui, "Unload", pal.warning, 72.0)
                .on_hover_text("Stop tracked backend and free GPU VRAM")
                .clicked()
            {
                actions.push(AppAction::UnloadBackend);
            }
            if is_swap_live
                && strip_button(ui, pal, "Soft Unload", false)
                    .on_hover_text("Unload loaded models in llama-swap without stopping the router")
                    .clicked()
            {
                actions.push(AppAction::SoftUnloadSwap);
            }
            if is_swap_live
                && strip_button(ui, pal, "Swap UI", false)
                    .on_hover_text("Open llama-swap web dashboard")
                    .clicked()
            {
                actions.push(AppAction::OpenSwapUi);
            }
        } else if hero_button(ui, "Launch Set", pal.accent, 92.0)
            .on_hover_text("Start active Routing Set")
            .clicked()
        {
            actions.push(AppAction::LaunchActiveSet);
        }

        // Frontend launcher + browser link
        let fe_name = state.cfg.frontend.effective_name();
        let fe_label = if state.procs.frontend {
            format!("Stop {fe_name}")
        } else {
            fe_name.to_string()
        };
        if strip_button(ui, pal, &fe_label, state.procs.frontend)
            .on_hover_text("Start or stop configured chat frontend")
            .clicked()
        {
            actions.push(AppAction::ToggleFrontend);
        }
        if state.procs.frontend
            && strip_button(ui, pal, "Open UI", false)
                .on_hover_text(state.cfg.frontend.effective_url())
                .clicked()
        {
            actions.push(AppAction::OpenFrontendBrowser);
        }

        #[cfg(feature = "plus")]
        draw_plus_popovers(ui, state, pal, actions);

        let any_running = state.procs.backend
            || state.procs.frontend
            || state.procs.mcpo
            || state.procs.rpc_server;
        if any_running
            && hero_button(ui, "Stop All", pal.danger, 74.0)
                .on_hover_text("Stop all tracked services and close consoles")
                .clicked()
        {
            actions.push(AppAction::StopAll);
        }

        // Right-aligned workspace & persistence controls
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            if strip_button(ui, pal, "Drawer", state.drawer_open)
                .on_hover_text("Toggle Code / YAML & Help drawer")
                .clicked()
            {
                actions.push(AppAction::ToggleDrawer);
            }

            let is_classic = state.cfg.ui.ui_style == UiStyle::Classic19;
            let style_lbl = if is_classic { "1.9" } else { "2.0" };
            if strip_button(ui, pal, style_lbl, is_classic)
                .on_hover_text("Quick-toggle UI look: Classic 1.9 <-> Modern 2.0")
                .clicked()
            {
                actions.push(AppAction::SetUiStyle(state.cfg.ui.ui_style.toggle()));
            }
            if strip_button(ui, pal, "Edit", state.edit_mode)
                .on_hover_text("Toggle Stealth Edit Mode (Ctrl+E)")
                .clicked()
            {
                actions.push(AppAction::ToggleEditMode);
            }

            let dirty = state.has_unsaved_changes();
            let save_lbl = if dirty { "Save*" } else { "Save" };
            let save_resp = if dirty {
                hero_button(ui, save_lbl, pal.success, 58.0)
            } else {
                strip_button(ui, pal, save_lbl, false)
            };
            if save_resp
                .on_hover_text("Save config.toml & sync live llama-swap.yaml (Ctrl+S)")
                .clicked()
            {
                actions.push(AppAction::SaveConfig);
            }

            if strip_button(ui, pal, "FE Log", state.show_frontend_console)
                .on_hover_text("Toggle Frontend console window")
                .clicked()
            {
                actions.push(AppAction::ToggleFrontendConsole);
            }
            if strip_button(ui, pal, "Console", state.show_engine_console)
                .on_hover_text("Toggle Engine console window")
                .clicked()
            {
                actions.push(AppAction::ToggleEngineConsole);
            }
        });
    });
}

#[cfg(feature = "plus")]
fn draw_plus_popovers(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let has_services = state.cfg.plus.enable_mcpo
        || state
            .cfg
            .plus
            .companion_services
            .iter()
            .any(|s| s.enabled);

    if has_services {
        let pop_id = ui.make_persistent_id("hdr_services_pop");
        let mut open = ui.data_mut(|d| d.get_temp::<bool>(pop_id).unwrap_or(false));
        let btn = strip_button(ui, pal, "Services", open);
        if btn.clicked() {
            open = !open;
        }
        if open {
            let area_resp = egui::Area::new(pop_id.with("area"))
                .order(egui::Order::Foreground)
                .fixed_pos(btn.rect.left_bottom() + egui::vec2(0.0, 4.0))
                .show(ui.ctx(), |ui| {
                    elevated_card_frame(pal).show(ui, |ui| {
                        ui.set_min_width(210.0);
                        if state.cfg.plus.enable_mcpo {
                            ui.horizontal(|ui| {
                                status_dot_pill(ui, pal, "mcpo", state.procs.mcpo, pal.success);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let lbl = if state.procs.mcpo { "Stop" } else { "Start" };
                                        if ui.button(lbl).clicked() {
                                            actions.push(AppAction::ToggleMcpo);
                                            open = false;
                                        }
                                    },
                                );
                            });
                        }
                        for (idx, svc) in state.cfg.plus.companion_services.iter().enumerate() {
                            if !svc.enabled {
                                continue;
                            }
                            let up = state
                                .procs
                                .companion_running
                                .get(idx)
                                .copied()
                                .unwrap_or(false);
                            ui.horizontal(|ui| {
                                status_dot_pill(ui, pal, &svc.name, up, pal.success);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let lbl = if up { "Stop" } else { "Start" };
                                        if ui.button(lbl).clicked() {
                                            actions.push(AppAction::ToggleCompanion(idx));
                                            open = false;
                                        }
                                    },
                                );
                            });
                        }
                    });
                });
            if ui.input(|i| i.pointer.any_click())
                && !btn.hovered()
                && !area_resp.response.hovered()
            {
                open = false;
            }
        }
        ui.data_mut(|d| d.insert_temp(pop_id, open));
    }

    if !state.cfg.plus.quick_scripts.is_empty() {
        let pop_id = ui.make_persistent_id("hdr_tools_pop");
        let mut open = ui.data_mut(|d| d.get_temp::<bool>(pop_id).unwrap_or(false));
        let btn = strip_button(ui, pal, "Tools", open);
        if btn.clicked() {
            open = !open;
        }
        if open {
            let area_resp = egui::Area::new(pop_id.with("area"))
                .order(egui::Order::Foreground)
                .fixed_pos(btn.rect.left_bottom() + egui::vec2(0.0, 4.0))
                .show(ui.ctx(), |ui| {
                    elevated_card_frame(pal).show(ui, |ui| {
                        ui.set_min_width(180.0);
                        for (idx, sc) in state.cfg.plus.quick_scripts.iter().enumerate() {
                            if ui.button(&sc.label).clicked() {
                                actions.push(AppAction::RunQuickScript(idx));
                                open = false;
                            }
                        }
                    });
                });
            if ui.input(|i| i.pointer.any_click())
                && !btn.hovered()
                && !area_resp.response.hovered()
            {
                open = false;
            }
        }
        ui.data_mut(|d| d.insert_temp(pop_id, open));
    }
}