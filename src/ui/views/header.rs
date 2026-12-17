//! MODULE: src/ui/views/header.rs
//! OWNS: Exact v1.9.0 Top Bar Strip 1 (Hamburger, wordmark, service pills, Services dropdown, consoles, Stop All).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit, ui::views::header_telemetry
//! INVARIANTS: Zero direct process/disk calls; pushes every action into `actions: &mut Vec<AppAction>`.
//! TESTS: tests/arch_guards.rs

use super::header_telemetry::draw_telemetry_strip;
use crate::app::{AppAction, AppPage, AppState};
use crate::ui::kit::{
    MiniIcon, Palette, compact_strip_card, mini_icon_button, pill_badge, semibold_family,
    status_dot_pill_btn, strip_button_colored,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2};

#[cfg(feature = "plus")]
use crate::config::NodeRole;
#[cfg(feature = "plus")]
use crate::ui::kit::{blend_color, elevated_card_frame};

pub fn draw_header(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let hdr_w = (ui.available_width() - 2.0).max(320.0);
    draw_strip_one(ui, hdr_w, state, pal, actions);
    ui.add_space(4.0);
    draw_telemetry_strip(ui, hdr_w, state, pal, actions);
}

fn draw_strip_one(ui: &mut Ui, hdr_w: f32, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let emerald = Color32::from_rgb(16, 185, 129);
    let crimson = Color32::from_rgb(220, 38, 38);
    let edit_mode = state.edit_mode;

    #[allow(unused_mut)]
    let mut strip1_border: Option<Color32> = None;
    #[cfg(feature = "plus")]
    let sec_rpc_locked = state.cfg.secondary.role == NodeRole::Secondary
        && state.secondary_server.as_ref().is_some_and(|s| s.is_rpc_locked());
    #[cfg(feature = "plus")]
    if state.cfg.secondary.role == NodeRole::Secondary && !edit_mode {
        strip1_border = Some(if sec_rpc_locked {
            Color32::from_rgb(245, 158, 11)
        } else if pal.is_light {
            Color32::from_rgb(13, 148, 136)
        } else {
            Color32::from_rgb(34, 211, 238)
        });
    }

    ui.allocate_ui_with_layout(Vec2::new(hdr_w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(hdr_w);
        ui.set_max_width(hdr_w);
        compact_strip_card(ui, pal, strip1_border, |ui| {
            let h_in = (hdr_w - 22.0).max(240.0);
            ui.set_min_width(h_in);
            ui.set_max_width(h_in);
            let stop_slot_w = 166.0;
            let left_w = (h_in - stop_slot_w - 10.0).max(180.0);

            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    ui.horizontal_wrapped(|ui| {
                        if mini_icon_button(ui, pal, MiniIcon::Hamburger, "Open menu (Esc)", false).clicked() {
                            actions.push(AppAction::ToggleNav);
                        }
                        if state.page != AppPage::Dashboard
                            && strip_button_colored(ui, pal, "<- Main", true, pal.accent)
                                .on_hover_text("Return to main Dashboard")
                                .clicked()
                        {
                            actions.push(AppAction::SetPage(AppPage::Dashboard));
                        }
                        let mut wm_clicked = ui
                            .add(egui::Label::new(RichText::new(state.effective_title()).size(13.0).family(semibold_family()).color(if edit_mode { pal.edit_hl } else { pal.text_primary })).sense(Sense::click()).selectable(false))
                            .clicked();
                        let vf = Frame::NONE.fill(if pal.is_oled { Color32::BLACK } else { pal.bg_recessed }).stroke(Stroke::new(1.0, pal.item_border)).corner_radius(CornerRadius::same(5)).inner_margin(Margin::symmetric(5, 1)).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(state.patch.effective_version()).size(9.5).monospace().color(if edit_mode { pal.edit_hl } else { pal.text_muted })).sense(Sense::click()).selectable(false))
                        });
                        if vf.inner.clicked() { wm_clicked = true; }
                        if wm_clicked { actions.push(AppAction::ToggleEditMode); }
                        if edit_mode { pill_badge(ui, pal, "EDIT MODE", pal.edit_hl); }
                        #[cfg(feature = "plus")]
                        if state.cfg.secondary.role == NodeRole::Secondary {
                            let slbl = if state.cfg.secondary.label.trim().is_empty() { "SECONDARY" } else { state.cfg.secondary.label.trim() };
                            if sec_rpc_locked {
                                pill_badge(ui, pal, "SECONDARY \u{2022} RPC LOCKED", Color32::from_rgb(245, 158, 11));
                                if edit_mode && strip_button_colored(ui, pal, "Force Unlock", true, Color32::from_rgb(245, 158, 11)).clicked() {
                                    actions.push(AppAction::LanForceUnlock);
                                }
                            } else {
                                let sc = if pal.is_light { Color32::from_rgb(13, 148, 136) } else { Color32::from_rgb(34, 211, 238) };
                                pill_badge(ui, pal, &format!("SECONDARY: {slbl}"), sc);
                            }
                        }

                        ui.separator();

                        let eng_lbl = format!("Engine (:{})", state.cfg.network.server_port);
                        if status_dot_pill_btn(ui, pal, &eng_lbl, state.procs.backend, emerald, "Start or stop the active Routing Set inference engine.").clicked() {
                            actions.push(if state.procs.backend { AppAction::UnloadBackend } else { AppAction::LaunchActiveSet });
                        }
                        let fe_name = state.cfg.frontend.effective_name();
                        let fe_lbl = format!("{fe_name} (:{})", state.cfg.frontend.port);
                        if status_dot_pill_btn(ui, pal, &fe_lbl, state.procs.frontend, emerald, "Start or stop the configured chat frontend.").clicked() {
                            actions.push(AppAction::ToggleFrontend);
                        }

                        #[cfg(feature = "plus")]
                        draw_services_popover(ui, state, pal, emerald, actions);

                        ui.separator();
                        if status_dot_pill_btn(ui, pal, "Engine Console", state.show_engine_console, pal.accent, "Show or hide Engine / llama-swap console.").clicked() {
                            actions.push(AppAction::ToggleEngineConsole);
                        }
                        let fe_tag = if fe_name == "Open WebUI" { "OWU" } else { "Frontend" };
                        if status_dot_pill_btn(ui, pal, &format!("{fe_tag} Console"), state.show_frontend_console, emerald, "Show or hide Frontend console.").clicked() {
                            actions.push(AppAction::ToggleFrontendConsole);
                        }
                        let both_open = state.show_engine_console || state.show_frontend_console;
                        if strip_button_colored(ui, pal, if both_open { "Close Both" } else { "Open Both" }, false, pal.accent).clicked() {
                            if both_open {
                                if state.show_engine_console { actions.push(AppAction::ToggleEngineConsole); }
                                if state.show_frontend_console { actions.push(AppAction::ToggleFrontendConsole); }
                            } else {
                                if !state.show_engine_console { actions.push(AppAction::ToggleEngineConsole); }
                                if !state.show_frontend_console { actions.push(AppAction::ToggleFrontendConsole); }
                            }
                        }
                    });
                });

                ui.allocate_ui_with_layout(Vec2::new(stop_slot_w, 22.0), Layout::right_to_left(Align::Center), |ui| {
                    if ui.scope(|ui| {
                        ui.set_min_size(Vec2::new(72.0, 22.0));
                        strip_button_colored(ui, pal, "Stop All", true, crimson).on_hover_text("Stop inference engine, frontend, companion services, and close consoles.")
                    }).inner.clicked() {
                        actions.push(AppAction::StopAll);
                    }
                    let err_n = state.process.error_logs.len();
                    let err_lbl = if err_n > 0 { format!("Errors ({err_n})") } else { "Errors".to_string() };
                    let err_col = if err_n > 0 { Color32::from_rgb(244, 63, 94) } else { pal.accent };
                    if strip_button_colored(ui, pal, &err_lbl, state.show_error_log || err_n > 0, err_col).on_hover_text("Toggle Error & Diagnostics Log.").clicked() {
                        actions.push(AppAction::ToggleErrorLog);
                    }
                });
            });
        });
    });
}

#[cfg(feature = "plus")]
fn draw_services_popover(ui: &mut Ui, state: &AppState, pal: &Palette, emerald: Color32, actions: &mut Vec<AppAction>) {
    let total = state.cfg.plus.companion_services.iter().filter(|s| s.enabled && !s.name.trim().is_empty()).count() + usize::from(state.cfg.plus.enable_mcpo);
    if total == 0 { return; }
    let running = state.cfg.plus.companion_services.iter().enumerate().filter(|(i, s)| s.enabled && !s.name.trim().is_empty() && state.procs.companion_running.get(*i).copied().unwrap_or(false)).count()
        + usize::from(state.cfg.plus.enable_mcpo && state.procs.mcpo);

    let pop_id = ui.make_persistent_id("hdr_v19_services_pop");
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(pop_id).unwrap_or(false));
    let btn = services_dropdown_btn(ui, pal, running, total, open)
        .on_hover_text("Open companion services menu (start/stop services cleanly without crowding the header).");
    if btn.clicked() { open = !open; }
    if open {
        let area = egui::Area::new(pop_id.with("area")).order(egui::Order::Foreground).fixed_pos(btn.rect.left_bottom() + Vec2::new(0.0, 4.0)).show(ui.ctx(), |ui| {
            elevated_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(210.0);
                ui.label(RichText::new("COMPANION SERVICES").size(9.5).family(semibold_family()).color(pal.text_muted));
                ui.add_space(4.0);
                for (idx, svc) in state.cfg.plus.companion_services.iter().enumerate() {
                    if !svc.enabled || svc.name.trim().is_empty() { continue; }
                    let up = state.procs.companion_running.get(idx).copied().unwrap_or(false);
                    if status_dot_pill_btn(ui, pal, &svc.name, up, emerald, "Toggle service").clicked() {
                        actions.push(AppAction::ToggleCompanion(idx));
                        open = false;
                    }
                }
                if state.cfg.plus.enable_mcpo && status_dot_pill_btn(ui, pal, &format!("mcpo (:{})", state.cfg.plus.mcpo_port), state.procs.mcpo, emerald, "Toggle mcpo").clicked() {
                    actions.push(AppAction::ToggleMcpo);
                    open = false;
                }
            });
        });
        if ui.input(|i| i.pointer.any_click()) && !btn.hovered() && !area.response.hovered() { open = false; }
    }
    ui.data_mut(|d| d.insert_temp(pop_id, open));
}

#[cfg(feature = "plus")]
fn services_dropdown_btn(ui: &mut Ui, pal: &Palette, running_cnt: usize, total_cnt: usize, open: bool) -> egui::Response {
    let active = running_cnt > 0;
    let emerald = Color32::from_rgb(16, 185, 129);
    let label = format!("Services ({running_cnt}/{total_cnt})");
    let font = egui::FontId::new(11.0, semibold_family());
    let gm = ui.painter().layout_no_wrap(label.clone(), font.clone(), pal.text_primary);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new((gm.size().x + 38.0).max(98.0), 22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled { Color32::BLACK }
            else if open { blend_color(pal.bg_card, pal.accent, 0.16) }
            else if active { blend_color(pal.bg_card, emerald, 0.13) }
            else if hovered { pal.bg_hover } else { pal.btn_idle };
        let border = if open || hovered { pal.accent }
            else if active { if pal.is_oled { emerald } else { blend_color(pal.item_border, emerald, 0.65) } }
            else { pal.item_border };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(if open || active || hovered { 1.15 } else { 1.0 }, border), egui::StrokeKind::Inside);
        let dot = egui::pos2(rect.left() + 10.5, rect.center().y);
        if active {
            ui.painter().circle_stroke(dot, 5.2, Stroke::new(1.2, Color32::from_rgba_unmultiplied(emerald.r(), emerald.g(), emerald.b(), if pal.is_light { 58 } else { 78 })));
            ui.painter().circle_filled(dot, 3.2, emerald);
        } else {
            ui.painter().circle_filled(dot, 2.9, pal.text_muted.linear_multiply(0.50));
        }
        let tc = if open { pal.accent } else if active || hovered { pal.text_primary } else { pal.text_muted };
        let g = ui.painter().layout_no_wrap(label, font, tc);
        ui.painter().galley(egui::pos2(rect.left() + 20.0, rect.center().y - g.size().y * 0.5), g, tc);
        let ac = if active && !open { emerald } else { pal.accent };
        let (cx, cy) = (rect.right() - 10.5, rect.center().y);
        let pts = if open {
            vec![egui::pos2(cx, cy - 3.0), egui::pos2(cx - 4.0, cy + 2.8), egui::pos2(cx + 4.0, cy + 2.8)]
        } else {
            vec![egui::pos2(cx - 4.0, cy - 2.2), egui::pos2(cx + 4.0, cy - 2.2), egui::pos2(cx, cy + 3.5)]
        };
        ui.painter().add(egui::Shape::convex_polygon(pts, ac, Stroke::NONE));
    }
    resp
}