//! MODULE: src/ui/views/nav.rs
//! OWNS: Collapsible left hamburger navigation drawer for Dashboard, Setup pages & Appearance.
//! DEPENDS_ON: app::{AppAction, AppPage, AppState}, eframe::egui, ui::kit
//! INVARIANTS: Emits only `AppAction::SetPage` and `AppAction::CloseNav`; zero state mutation.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::ui::kit::{MiniIcon, Palette, mini_icon_button};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Ui, Vec2};

/// Draws the collapsible left navigation drawer when `state.nav_open` is true.
pub fn draw_nav_drawer(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Navigation")
                .size(13.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if mini_icon_button(ui, pal, MiniIcon::Close, "Close menu", false).clicked() {
                actions.push(AppAction::CloseNav);
            }
        });
    });
    ui.separator();
    ui.add_space(4.0);

    let items = [
        (AppPage::Dashboard, "Dashboard", "Routing Sets, Models & Inspector"),
        (AppPage::SetupPaths, "Setup: Paths & UI", "Models, Router, Frontend & Services"),
        (AppPage::SetupEngines, "Setup: Engines", "Engine Families, Versions & Schemas"),
        (AppPage::SetupLan, "Setup: LAN & Nodes", "Secondary RPC & Plus Orchestration"),
        (AppPage::Appearance, "Appearance", "OLED / Grey / Light Themes & Accents"),
    ];

    for (page, title, sub) in items {
        let active = state.page == page;
        let fill = if active { pal.accent_soft } else { Color32::TRANSPARENT };
        let stroke = if active {
            Stroke::new(1.0, pal.accent)
        } else {
            Stroke::new(1.0, Color32::TRANSPARENT)
        };
        let btn = egui::Button::new(
            RichText::new(title)
                .size(12.5)
                .strong()
                .color(if active { pal.accent } else { pal.text_primary }),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(ui.available_width(), 30.0));

        if ui.add(btn).on_hover_text(sub).clicked() {
            actions.push(AppAction::SetPage(page));
            actions.push(AppAction::CloseNav);
        }
        ui.add_space(2.0);
    }

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "AI Control Center {} ({})",
                state.patch.effective_version(),
                state.patch.tier_name()
            ))
            .size(10.5)
            .color(pal.text_muted),
        );
        ui.separator();
    });
}