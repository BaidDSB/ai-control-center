//! MODULE: src/ui/views/consoles.rs
//! OWNS: Floating `Engine Console`, `Frontend Console`, and `Error Log` windows with filter & Copy All.
//! DEPENDS_ON: app::{AppAction, AppState}, eframe::egui, platform::copy_to_clipboard, ui::kit
//! INVARIANTS: Bounded rendering using ring-buffered console lines; never blocks the UI thread.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::platform::copy_to_clipboard;
use crate::ui::kit::{Palette, matches_filter, recessed_card_frame, search_input_box, strip_button};
use eframe::egui::{self, Context, RichText, Vec2};

/// Renders any open floating console or error log windows.
pub fn draw_floating_consoles(
    ctx: &Context,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    if state.show_engine_console {
        let mut open = true;
        egui::Window::new("Engine Console")
            .open(&mut open)
            .default_size(Vec2::new(760.0, 360.0))
            .resizable(true)
            .show(ctx, |ui| {
                let filter_id = ui.make_persistent_id("eng_console_filter");
                let mut filter = ui.data_mut(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
                ui.horizontal(|ui| {
                    search_input_box(ui, pal, &mut filter, "Filter console lines...");
                    if strip_button(ui, pal, "Copy All", false).clicked() {
                        let all: String = state
                            .process
                            .engine_console
                            .lines
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n");
                        copy_to_clipboard(&all);
                        actions.push(AppAction::SetStatus("Copied Engine Console.".into()));
                    }
                    if strip_button(ui, pal, "Clear", false).clicked() {
                        state.process.engine_console.clear();
                    }
                });
                ui.add_space(4.0);
                render_log_well(ui, pal, "eng_log_scroll", &state.process.engine_console.lines, &filter);
                ui.data_mut(|d| d.insert_temp(filter_id, filter));
            });

        if !open {
            actions.push(AppAction::ToggleEngineConsole);
        }
    }

    if state.show_frontend_console {
        let mut open = true;
        egui::Window::new("Frontend Console")
            .open(&mut open)
            .default_size(Vec2::new(700.0, 320.0))
            .resizable(true)
            .show(ctx, |ui| {
                let filter_id = ui.make_persistent_id("fe_console_filter");
                let mut filter = ui.data_mut(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
                ui.horizontal(|ui| {
                    search_input_box(ui, pal, &mut filter, "Filter frontend logs...");
                    if strip_button(ui, pal, "Copy All", false).clicked() {
                        let all: String = state
                            .process
                            .frontend_console
                            .lines
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n");
                        copy_to_clipboard(&all);
                        actions.push(AppAction::SetStatus("Copied Frontend Console.".into()));
                    }
                    if strip_button(ui, pal, "Clear", false).clicked() {
                        state.process.frontend_console.clear();
                    }
                });
                ui.add_space(4.0);
                render_log_well(ui, pal, "fe_log_scroll", &state.process.frontend_console.lines, &filter);
                ui.data_mut(|d| d.insert_temp(filter_id, filter));
            });

        if !open {
            actions.push(AppAction::ToggleFrontendConsole);
        }
    }

    if state.show_error_log {
        let mut open = true;
        egui::Window::new("Error Log")
            .open(&mut open)
            .default_size(Vec2::new(620.0, 260.0))
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if strip_button(ui, pal, "Copy Errors", false).clicked() {
                        copy_to_clipboard(&state.process.error_logs.join("\n"));
                    }
                    if strip_button(ui, pal, "Clear Errors", false).clicked() {
                        actions.push(AppAction::ClearErrors);
                    }
                });
                ui.add_space(4.0);
                recessed_card_frame(pal).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("err_log_scroll")
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if state.process.error_logs.is_empty() {
                                ui.label(RichText::new("No errors recorded.").color(pal.text_muted));
                            } else {
                                for err in &state.process.error_logs {
                                    ui.label(
                                        RichText::new(err)
                                            .monospace()
                                            .size(11.5)
                                            .color(pal.danger),
                                    );
                                }
                            }
                        });
                });
            });
        if !open {
            actions.push(AppAction::ToggleErrorLog);
        }
    }
}

fn render_log_well<'a>(
    ui: &mut egui::Ui,
    pal: &Palette,
    salt: &str,
    lines: impl IntoIterator<Item = &'a String>,
    filter: &str,
) {
    recessed_card_frame(pal).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(salt)
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for line in lines {
                    if matches_filter(filter, &[line.as_str()]) {
                        ui.label(
                            RichText::new(line)
                                .monospace()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                    }
                }
            });
    });
}