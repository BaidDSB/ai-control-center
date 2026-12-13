//! MODULE: src/ui/views/status_bar.rs
//! OWNS: Bottom status strip showing live backend/model state, API bind address, toasts & Error Log.
//! DEPENDS_ON: app::{AppAction, AppState}, eframe::egui, ui::kit
//! INVARIANTS: Pure read-only status rendering; clicking Errors pushes `AppAction::ToggleErrorLog`.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::ui::kit::{Palette, status_dot_pill, strip_button};
use eframe::egui::{self, RichText, Ui};

/// Renders the compact bottom status strip.
pub fn draw_status_bar(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        let active_label = if state.procs.backend {
            if let Some(loaded) = state
                .swap_running
                .as_ref()
                .and_then(|v| v.first())
                .map(|m| m.model.as_str())
            {
                format!("Loaded: {loaded}")
            } else if let Some(b) = state.running.backend.as_ref() {
                format!("Running: {}", b.label)
            } else {
                "Running".to_string()
            }
        } else {
            "Idle".to_string()
        };

        status_dot_pill(
            ui,
            pal,
            &active_label,
            state.procs.backend,
            pal.success,
        );

        ui.label(
            RichText::new(format!(
                "API {}:{}",
                state.cfg.network.server_host, state.cfg.network.server_port
            ))
            .monospace()
            .size(11.0)
            .color(pal.text_muted),
        );

        ui.separator();
        ui.label(
            RichText::new(&state.status_msg)
                .size(11.5)
                .color(pal.text_secondary),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let err_n = state.process.error_logs.len();
            let err_lbl = if err_n > 0 {
                format!("Errors ({err_n})")
            } else {
                "Errors".to_string()
            };
            if strip_button(ui, pal, &err_lbl, state.show_error_log || err_n > 0)
                .on_hover_text("Toggle Error Log viewer")
                .clicked()
            {
                actions.push(AppAction::ToggleErrorLog);
            }
        });
    });
}