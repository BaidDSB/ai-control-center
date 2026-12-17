//! MODULE: src/ui/views/nav.rs
//! OWNS: Exact v1.9.0 226px collapsible left MENU drawer (Setup pages, Mode & Panels, Auto-Unload timer).
//! DEPENDS_ON: app::{AppAction, AppPage, AppState, RightDrawerTab}, config::format_mm_ss, eframe::egui, ui::kit
//! INVARIANTS: Emits only AppAction commands; never mutates AppState directly.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState, RightDrawerTab};
use crate::config::format_mm_ss;
use crate::ui::kit::{
    Palette, blend_color, capsule_switch, contrast_text_on, semibold_family,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

fn section_heading(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new(text).size(10.0).family(semibold_family()).color(pal.text_muted),
        )
        .selectable(false),
    );
    ui.add_space(2.0);
}

#[allow(clippy::too_many_arguments)]
fn nav_row(
    ui: &mut Ui,
    pal: &Palette,
    width: f32,
    label: &str,
    active: bool,
    accent: Color32,
    badge: Option<(&str, Color32)>,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            Color32::BLACK
        } else if active {
            blend_color(pal.bg_card, accent, 0.16)
        } else if hovered {
            pal.bg_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        }
        if pal.is_oled && (active || hovered) {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(if active { 1.2 } else { 1.0 }, if active { accent } else { pal.item_border }),
                StrokeKind::Inside,
            );
        } else if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0, blend_color(pal.border, accent, 0.45)),
                StrokeKind::Inside,
            );
        }
        if active {
            let bar = Rect::from_min_max(Pos2::new(rect.left() + 3.0, rect.top() + 5.0), Pos2::new(rect.left() + 6.0, rect.bottom() - 5.0));
            ui.painter().rect_filled(bar, CornerRadius::same(2), accent);
        }

        let txt_col = if active || hovered { pal.text_primary } else { pal.text_muted };
        let g = ui.painter().layout_no_wrap(label.to_string(), FontId::new(12.0, semibold_family()), txt_col);
        ui.painter().galley(Pos2::new(rect.left() + 14.0, rect.center().y - g.size().y * 0.5), g, txt_col);

        if let Some((btxt, bcol)) = badge {
            let bg = ui.painter().layout_no_wrap(btxt.to_string(), FontId::new(10.5, semibold_family()), bcol);
            ui.painter().galley(Pos2::new(rect.right() - bg.size().x - 8.0, rect.center().y - bg.size().y * 0.5), bg, bcol);
        }
    }
    if tooltip.is_empty() { resp } else { resp.on_hover_text(tooltip) }
}

pub fn draw_nav_drawer(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let item_w = (ui.available_width() - 2.0).max(160.0);
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new("MENU").size(12.0).family(semibold_family()).color(pal.text_primary),
            )
            .selectable(false),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("X").on_hover_text("Close menu (Esc)").clicked() {
                actions.push(AppAction::CloseNav);
            }
        });
    });
    ui.add_space(4.0);
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("cc_v19_menu_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if state.page != AppPage::Dashboard {
                ui.add_space(4.0);
                if nav_row(ui, pal, item_w, "<- Back to Main", false, pal.accent, None, "Return to Main Dashboard").clicked() {
                    actions.push(AppAction::SetPage(AppPage::Dashboard));
                }
                ui.add_space(4.0);
                ui.separator();
            }

            section_heading(ui, pal, "SETUP");
            for (page, lbl, tip) in [
                (AppPage::SetupPaths, "Paths & Folders", "Global paths, folders, Frontend & Companion Services"),
                (AppPage::SetupEngines, "Engines & Schemas", "Engine Families, Versions & engine_schemas.toml"),
                (AppPage::SetupLan, "LAN & Nodes", "Secondary Node & LAN RPC / Peer orchestration"),
                (AppPage::Appearance, "Appearance", "Surface theme (True OLED / Dark / Light) & accents"),
            ] {
                let active = state.page == page;
                if nav_row(ui, pal, item_w, lbl, active, pal.accent, None, tip).clicked() {
                    actions.push(AppAction::SetPage(if active { AppPage::Dashboard } else { page }));
                }
            }

            ui.add_space(6.0);
            ui.separator();
            section_heading(ui, pal, "MODE & PANELS");

            let edit_badge = if state.edit_mode { Some(("ON", pal.edit_hl)) } else { Some(("OFF", pal.text_muted)) };
            if nav_row(ui, pal, item_w, "Edit Mode", state.edit_mode, pal.edit_hl, edit_badge, "Unlock or lock editing (Ctrl+E)").clicked() {
                actions.push(AppAction::ToggleEditMode);
            }

            let code_open = state.drawer_open && state.drawer_tab == RightDrawerTab::CodeYaml;
            if nav_row(ui, pal, item_w, "Code / YAML", code_open, pal.accent, None, "Toggle live CLI & llama-swap YAML diff drawer").clicked() {
                if code_open {
                    actions.push(AppAction::ToggleDrawer);
                } else {
                    actions.push(AppAction::SetDrawerTab(RightDrawerTab::CodeYaml));
                }
            }

            #[cfg(feature = "plus")]
            {
                let help_open = state.drawer_open && state.drawer_tab == RightDrawerTab::Help;
                if nav_row(ui, pal, item_w, "Help Notes", help_open, pal.accent, None, "Toggle right Help reference drawer").clicked() {
                    if help_open {
                        actions.push(AppAction::ToggleDrawer);
                    } else {
                        actions.push(AppAction::SetDrawerTab(RightDrawerTab::Help));
                    }
                }
            }

            ui.add_space(6.0);
            ui.separator();
            section_heading(ui, pal, "AUTO-UNLOAD");

            let draft_id = ui.make_persistent_id("cc_v19_idle_draft");
            let (mut en, mut mins, mut secs) = ui.data_mut(|d| {
                d.get_temp::<(bool, u32, u32)>(draft_id).unwrap_or((
                    state.cfg.ui.auto_unload_enabled,
                    state.cfg.ui.auto_unload_seconds / 60,
                    state.cfg.ui.auto_unload_seconds % 60,
                ))
            });

            Frame::NONE
                .fill(pal.bg_recessed)
                .stroke(Stroke::new(1.0, pal.item_border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(8, 7))
                .show(ui, |ui| {
                    let card_w = (item_w - 18.0).max(140.0);
                    ui.set_min_width(card_w);
                    ui.set_max_width(card_w);

                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new("Idle Dismount").size(11.5).family(semibold_family()).color(pal.text_primary)).selectable(false));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if capsule_switch(ui, pal, &mut en).changed() {
                                let total = mins.min(720) * 60 + secs.min(59);
                                actions.push(AppAction::SetAutoUnload { enabled: en && total > 0, seconds: total });
                            }
                        });
                    });

                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.add_sized([72.0, 22.0], egui::DragValue::new(&mut mins).range(0..=720).speed(1).suffix(" m"));
                        ui.label(RichText::new(":").size(12.0).family(semibold_family()).color(pal.text_muted));
                        ui.add_sized([72.0, 22.0], egui::DragValue::new(&mut secs).range(0..=59).speed(1).suffix(" s"));
                    });

                    let total = mins.min(720) * 60 + secs.min(59);
                    let dirty = total != state.cfg.ui.auto_unload_seconds || en != state.cfg.ui.auto_unload_enabled;
                    let save_lbl = if total == 0 { "Save (Disable)" } else if dirty { "Save Timer" } else { "Saved" };
                    ui.add_space(5.0);
                    let btn = if dirty {
                        if pal.is_oled {
                            egui::Button::new(RichText::new(save_lbl).size(11.0).family(semibold_family()).color(pal.accent))
                                .fill(Color32::BLACK).stroke(Stroke::new(1.2, pal.accent)).corner_radius(CornerRadius::same(6))
                        } else {
                            egui::Button::new(RichText::new(save_lbl).size(11.0).family(semibold_family()).color(contrast_text_on(pal.accent)))
                                .fill(pal.accent).corner_radius(CornerRadius::same(6))
                        }
                    } else {
                        egui::Button::new(RichText::new(save_lbl).size(11.0).family(semibold_family()).color(pal.text_muted))
                            .fill(if pal.is_oled { Color32::BLACK } else { pal.btn_idle })
                            .stroke(Stroke::new(1.0, pal.item_border))
                            .corner_radius(CornerRadius::same(6))
                    };
                    if ui.add_sized([card_w, 24.0], btn).clicked() {
                        en = total > 0;
                        actions.push(AppAction::SetAutoUnload { enabled: en, seconds: total });
                        actions.push(AppAction::SaveConfig);
                    }

                    ui.add_space(4.0);
                    let footer = if !state.cfg.ui.auto_unload_enabled || state.cfg.ui.auto_unload_seconds == 0 {
                        "Status: Disabled".to_string()
                    } else {
                        format!("Active: {} (TTL + Direct)", format_mm_ss(state.cfg.ui.auto_unload_seconds))
                    };
                    ui.add(egui::Label::new(RichText::new(footer).size(10.0).monospace().color(pal.text_muted)).selectable(false));
                });

            ui.data_mut(|d| d.insert_temp(draft_id, (en, mins, secs)));
        });
}