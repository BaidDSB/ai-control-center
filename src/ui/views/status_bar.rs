//! MODULE: src/ui/views/status_bar.rs
//! OWNS: Exact v1.9.0 compact STATUS strip rendered directly beneath Strip 2.
//! DEPENDS_ON: app::{AppAction, AppPage, AppState}, eframe::egui, ui::kit
//! INVARIANTS: Pure read-only status rendering; shows STATUS label, status message, and active page badge.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::ui::kit::{Palette, contrast_text_on, pill_badge, semibold_family};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};

fn page_label(page: AppPage) -> &'static str {
    match page {
        AppPage::Dashboard => "Main Dashboard",
        AppPage::SetupPaths => "Paths & Folders",
        AppPage::SetupEngines => "Engines & Schemas",
        AppPage::SetupLan => "LAN & Nodes",
        AppPage::Appearance => "Appearance",
    }
}

pub fn draw_status_bar(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    _actions: &mut Vec<AppAction>,
) {
    let status_w = (ui.available_width() - 2.0).max(320.0);
    ui.allocate_ui_with_layout(egui::vec2(status_w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(status_w);
        ui.set_max_width(status_w);
        Frame::NONE
            .fill(pal.bg_card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 2))
            .show(ui, |ui| {
                let inner_w = (status_w - 20.0).max(200.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal(|ui| {
                    let st_col = if state.edit_mode {
                        pal.edit_hl
                    } else if pal.is_light && contrast_text_on(pal.accent) != Color32::WHITE {
                        pal.text_primary
                    } else {
                        pal.accent
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new("STATUS").size(10.0).family(semibold_family()).color(pal.text_muted),
                        )
                        .selectable(false),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(RichText::new(&state.status_msg).size(11.5).color(st_col))
                            .truncate()
                            .selectable(false),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        pill_badge(ui, pal, page_label(state.page), pal.accent);
                    });
                });
            });
    });
}