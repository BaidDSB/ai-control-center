//! MODULE: src/ui/views/appearance.rs
//! OWNS: Appearance & ergonomics settings page (OLED/Grey/Light themes, per-theme accents, window prefs).
//! DEPENDS_ON: app::{AppAction, AppState}, config::ThemeMode, eframe::egui, ui::kit
//! INVARIANTS: Each surface theme saves and edits its own independent accent RGB cleanly.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::config::ThemeMode;
use crate::ui::kit::{
    ACCENT_SWATCHES, Palette, capsule_switch, property_row, rgb_to_color32, section_disclosure,
    segmented_control, strip_button,
};
use eframe::egui::{self, CornerRadius, RichText, Stroke, Ui, Vec2};

/// Renders the `Appearance` workspace page.
pub fn draw_appearance(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        if strip_button(ui, pal, "<- Back to Main", false).clicked() {
            actions.push(AppAction::SetPage(AppPage::Dashboard));
        }
        ui.label(RichText::new("Appearance & Desktop Ergonomics").size(16.0).strong().color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.has_unsaved_changes() && strip_button(ui, pal, "\u{2022} Save Changes", true).clicked() {
                actions.push(AppAction::SaveConfig);
            }
        });
    });
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("appearance_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let active_mode = state.cfg.ui.effective_theme();

            section_disclosure(ui, pal, "app_theme_sec", "Surface Theme & Accent", None, true, |ui| {
                property_row(
                    ui,
                    pal,
                    "Surface Theme",
                    "OLED Black (#000000), Dark Grey, or Warm Matte Light.",
                    "",
                    |ui| {
                        let mut mode = active_mode;
                        if segmented_control(
                            ui,
                            pal,
                            &mut mode,
                            &[
                                (ThemeMode::OledBlack, "OLED Black"),
                                (ThemeMode::DarkGrey, "Dark Grey"),
                                (ThemeMode::WarmLight, "Warm Light"),
                            ],
                        ) {
                            actions.push(AppAction::SetTheme(mode));
                        }
                    },
                );

                property_row(
                    ui,
                    pal,
                    "OS Theme Sync",
                    "Follow Windows/Linux Light or Dark mode automatically.",
                    "",
                    |ui| {
                        let following = !state.cfg.ui.theme_user_selected;
                        if strip_button(
                            ui,
                            pal,
                            if following { "Following System" } else { "Follow System" },
                            following,
                        )
                        .clicked()
                        {
                            actions.push(AppAction::FollowSystemTheme);
                        }
                    },
                );

                let mut accent_rgb = state.cfg.ui.accent_for(active_mode);
                property_row(
                    ui,
                    pal,
                    &format!("{} Accent", active_mode.label()),
                    "Saved independently for each surface theme.",
                    "",
                    |ui| {
                        for (name, rgb) in ACCENT_SWATCHES {
                            let selected = accent_rgb == rgb;
                            let btn = egui::Button::new("")
                                .fill(rgb_to_color32(rgb))
                                .stroke(if selected {
                                    Stroke::new(2.0, pal.text_primary)
                                } else {
                                    Stroke::new(1.0, pal.border)
                                })
                                .corner_radius(CornerRadius::same(10))
                                .min_size(Vec2::splat(20.0));
                            if ui.add(btn).on_hover_text(name).clicked() {
                                actions.push(AppAction::SetThemeAccent {
                                    mode: active_mode,
                                    rgb,
                                });
                            }
                        }
                    },
                );

                property_row(ui, pal, "Custom Accent RGB", "Fine-tune exact RGB channels.", "", |ui| {
                    let mut changed = false;
                    changed |= ui.add(egui::DragValue::new(&mut accent_rgb[2]).prefix("B ")).changed();
                    changed |= ui.add(egui::DragValue::new(&mut accent_rgb[1]).prefix("G ")).changed();
                    changed |= ui.add(egui::DragValue::new(&mut accent_rgb[0]).prefix("R ")).changed();
                    if changed {
                        actions.push(AppAction::SetThemeAccent {
                            mode: active_mode,
                            rgb: accent_rgb,
                        });
                    }
                });
            });

            ui.add_space(6.0);
            section_disclosure(ui, pal, "app_ergo_sec", "Telemetry & Desktop Options", None, true, |ui| {
                property_row(ui, pal, "Window Title Override", "Leave blank to use default tier title.", "", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.cfg.ui.app_title)
                            .hint_text("AI Control Center")
                            .desired_width(220.0),
                    );
                });
                property_row(
                    ui,
                    pal,
                    "Header VRAM Sparkline",
                    "Shows a 60-second GPU VRAM history line next to the meter.",
                    "",
                    |ui| {
                        capsule_switch(ui, pal, &mut state.cfg.ui.show_vram_sparkline);
                    },
                );
                property_row(
                    ui,
                    pal,
                    "External Console Windows",
                    "Spawns engines & frontend in separate OS terminal windows instead of embedded logs.",
                    "",
                    |ui| {
                        capsule_switch(ui, pal, &mut state.cfg.ui.use_external_consoles);
                    },
                );
                #[cfg(windows)]
                property_row(
                    ui,
                    pal,
                    "Close to System Tray",
                    "Closing the window minimizes to the Windows System Tray instead of quitting.",
                    "",
                    |ui| {
                        capsule_switch(ui, pal, &mut state.cfg.ui.minimize_to_tray);
                    },
                );
            });
        });
}