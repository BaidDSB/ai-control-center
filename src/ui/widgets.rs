#![allow(dead_code)]

use super::fonts::semibold_family;
use super::theme::{blend_color, contrast_on, UiPalette};
use eframe::egui;

/// Elevated WinUI 3 / Fluent 2 card.
/// On OLED Black: pure `#000000` fill + crisp theme-controlled 1px outline (no glow/grey fill).
/// On Dark Grey / Warm Matte Light: elevated surface + soft shadow + 1px top specular highlight.
pub(crate) fn elevated_card<R>(
    ui: &mut egui::Ui,
    pal: UiPalette,
    border_override: Option<egui::Color32>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let border = border_override.unwrap_or(pal.card_border);
    let shadow = if pal.is_oled {
        egui::Shadow::NONE
    } else {
        egui::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: pal.shadow_color,
        }
    };
    let resp = egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .shadow(shadow)
        .show(ui, add_contents);

    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 0.5;
        ui.painter().line_segment(
            [egui::pos2(r.left() + 10.0, y), egui::pos2(r.right() - 10.0, y)],
            egui::Stroke::new(1.0, pal.card_top_hl),
        );
    }
    resp
}

/// Recessed sub-card for grouped sections (Blender / Fluent interior well).
pub(crate) fn recessed_subcard<R>(
    ui: &mut egui::Ui,
    pal: UiPalette,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Frame::NONE
        .fill(pal.well_bg)
        .stroke(egui::Stroke::new(1.0, pal.item_border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, add_contents)
}

/// Soft tinted ghost badge (OrbStack style). On OLED Black: pure `#000000` fill + colored 1px outline.
pub(crate) fn ghost_badge(ui: &mut egui::Ui, pal: UiPalette, color: egui::Color32, label: &str) {
    let fill = if pal.is_oled {
        egui::Color32::BLACK
    } else if pal.is_light {
        blend_color(pal.card_bg, color, 0.14)
    } else {
        blend_color(pal.card_bg, color, 0.16)
    };
    let stroke_col = if pal.is_oled {
        color
    } else {
        blend_color(pal.card_border, color, 0.55)
    };
    let txt_col = if pal.is_light {
        blend_color(egui::Color32::from_rgb(24, 20, 16), color, 0.70)
    } else {
        blend_color(egui::Color32::WHITE, color, 0.65)
    };
    egui::Frame::NONE
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke_col))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(10.5)
                        .family(semibold_family())
                        .color(txt_col),
                )
                .selectable(false),
            );
        });
}

/// OrbStack-style clickable service status pill with crisp painted status dot.
pub(crate) fn status_dot_pill(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    active: bool,
    dot_color: egui::Color32,
    tooltip: &str,
) -> egui::Response {
    let desired_h = 26.0;
    let font = egui::FontId::new(12.0, semibold_family());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, pal.text);
    let desired_w = (galley.size().x + 30.0).max(68.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, desired_h), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if active {
            blend_color(pal.card_bg, dot_color, 0.15)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };
        let border = if active {
            dot_color
        } else if hovered {
            pal.accent
        } else {
            pal.item_border
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(if active || hovered { 1.2 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let dot_center = egui::pos2(rect.left() + 11.0, rect.center().y);
        let eff_dot = if active {
            dot_color
        } else {
            pal.muted.linear_multiply(0.55)
        };
        ui.painter().circle_filled(dot_center, 3.8, eff_dot);

        let text_pos = egui::pos2(rect.left() + 21.0, rect.center().y - galley.size().y * 0.5);
        let txt_col = if active { pal.text } else { pal.muted };
        let g2 = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::new(12.0, semibold_family()),
            txt_col,
        );
        ui.painter().galley(text_pos, g2, txt_col);
    }

    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// WinUI 3 / OrbStack borderless selection row with 3px vertical left accent rail when selected.
pub(crate) fn fluent_select_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    selected: bool,
    accent_bar: egui::Color32,
    height: f32,
    paint_content: impl FnOnce(&mut egui::Ui, egui::Rect),
) -> egui::Response {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, height), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if selected {
            pal.item_sel_bg
        } else if hovered {
            pal.row_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        if fill != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(7), fill);
        }
        if pal.is_oled && (selected || hovered) {
            let stroke_col = if selected { accent_bar } else { pal.item_border };
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(if selected { 1.25 } else { 1.0 }, stroke_col),
                egui::StrokeKind::Inside,
            );
        } else if selected {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.0, blend_color(pal.card_border, accent_bar, 0.5)),
                egui::StrokeKind::Inside,
            );
        }
        if selected {
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 3.0, rect.top() + 5.0),
                egui::pos2(rect.left() + 6.0, rect.bottom() - 5.0),
            );
            ui.painter()
                .rect_filled(bar, egui::CornerRadius::same(2), accent_bar);
        }
        let inner = rect.shrink2(egui::vec2(12.0, 2.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        paint_content(&mut child, inner);
    }

    resp
}

/// Smooth single-open accordion header for Model Groups.
/// Returns `(clicked, open_t)` where `open_t` smoothly animates `0.0..=1.0` in 120 ms (0% idle CPU).
pub(crate) fn accordion_group_header(
    ui: &mut egui::Ui,
    pal: UiPalette,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    sub_count: usize,
    is_open: bool,
    has_active_child: bool,
) -> (egui::Response, f32) {
    let anim_id = ui.make_persistent_id(("acc_grp_anim", id_salt));
    let open_t = ui.ctx().animate_bool_with_time(anim_id, is_open, 0.12);
    let accent = if has_active_child || is_open {
        pal.accent
    } else {
        pal.item_border
    };

    let resp = fluent_select_row(ui, pal, is_open, accent, 34.0, |ui, _r| {
        let chevron = if is_open { "v" } else { ">" };
        ui.add(
            egui::Label::new(
                egui::RichText::new(chevron)
                    .size(11.0)
                    .monospace()
                    .color(if is_open { pal.accent } else { pal.muted }),
            )
            .selectable(false),
        );
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .size(13.0)
                    .family(semibold_family())
                    .color(pal.text),
            )
            .truncate()
            .selectable(false),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ghost_badge(
                ui,
                pal,
                if is_open { pal.accent } else { pal.muted },
                &sub_count.to_string(),
            );
        });
    });

    (resp, open_t)
}

/// Fluent segmented toggle bar (e.g., Simple | Advanced, OLED | Dark | Light).
pub(crate) fn segmented_toggle<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    pal: UiPalette,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::NONE
        .fill(pal.well_bg)
        .stroke(egui::Stroke::new(1.0, pal.item_border))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, label) in items {
                    let active = *current == val;
                    let fill = if pal.is_oled {
                        egui::Color32::BLACK
                    } else if active {
                        pal.accent
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let txt = if pal.is_oled {
                        if active { pal.accent } else { pal.muted }
                    } else if active {
                        contrast_on(pal.accent)
                    } else {
                        pal.muted
                    };
                    let stroke = if pal.is_oled && active {
                        egui::Stroke::new(1.2, pal.accent)
                    } else {
                        egui::Stroke::NONE
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .size(11.5)
                            .family(semibold_family())
                            .color(txt),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(egui::CornerRadius::same(5));
                    if ui.add(btn).clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Blender-style text-driven 2-column property row:
/// Option name aligned cleanly on the LEFT, control/widget aligned on the RIGHT.
pub(crate) fn property_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width().max(260.0);
    let label_w = (total_w * 0.42).clamp(135.0, 240.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let mut lresp = ui.add(
                    egui::Label::new(egui::RichText::new(label).size(12.0).color(pal.text))
                        .truncate()
                        .selectable(false),
                );
                if let Some(flag) = flag_hint
                    && !flag.is_empty()
                {
                    let fresp = ui.add(
                        egui::Label::new(
                            egui::RichText::new(flag)
                                .size(10.5)
                                .monospace()
                                .color(pal.muted),
                        )
                        .selectable(false),
                    );
                    lresp = lresp.union(fresp);
                }
                if !tooltip.is_empty() {
                    lresp.on_hover_text(tooltip);
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui);
        });
    });
}

/// WinUI 3 Fluent setting row (Title + muted subtitle on the left, control on the right).
pub(crate) fn fluent_setting_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    title: &str,
    subtitle: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(title)
                        .size(12.5)
                        .family(semibold_family())
                        .color(pal.text),
                )
                .selectable(false),
            );
            if !subtitle.is_empty() {
                ui.add(
                    egui::Label::new(egui::RichText::new(subtitle).size(10.5).color(pal.muted))
                        .selectable(false),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui);
        });
    });
}

/// Mission Center style telemetry meter: tabular monospace value + 5px rounded bar + optional sparkline.
#[allow(clippy::too_many_arguments)]
pub(crate) fn telemetry_meter(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    value_text: &str,
    ratio: f32,
    width: f32,
    history: Option<&[f32]>,
    hover_text: &str,
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let bar_col = if clamped >= 0.90 {
        egui::Color32::from_rgb(244, 63, 94) // Rose
    } else if clamped >= 0.72 {
        egui::Color32::from_rgb(245, 158, 11) // Amber
    } else {
        egui::Color32::from_rgb(16, 185, 129) // Emerald
    };

    let resp = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 28.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(label).size(10.5).color(pal.muted))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(value_text)
                                    .size(10.5)
                                    .monospace()
                                    .color(pal.text),
                            )
                            .selectable(false),
                        );
                    });
                });

                let bar_h = if history.is_some_and(|h| h.len() >= 2) {
                    10.0
                } else {
                    5.0
                };
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, bar_h), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    if let Some(samples) = history
                        && samples.len() >= 2
                    {
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(3), pal.well_bg);
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(3),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let n = (samples.len() - 1) as f32;
                        let pts: Vec<egui::Pos2> = samples
                            .iter()
                            .enumerate()
                            .map(|(idx, &v)| {
                                let x = rect.left() + 1.0 + (idx as f32 / n) * (rect.width() - 2.0);
                                let y = rect.bottom()
                                    - 1.0
                                    - v.clamp(0.0, 1.0) * (rect.height() - 2.0);
                                egui::pos2(x, y)
                            })
                            .collect();
                        ui.painter()
                            .add(egui::Shape::line(pts, egui::Stroke::new(1.4, bar_col)));
                    } else {
                        let track_fill = if pal.is_oled {
                            egui::Color32::BLACK
                        } else {
                            pal.well_bg
                        };
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(3),
                            track_fill,
                        );
                        if pal.is_oled {
                            ui.painter().rect_stroke(
                                rect,
                                egui::CornerRadius::same(3),
                                egui::Stroke::new(1.0, pal.item_border),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let fill_w = (rect.width() * clamped).max(if clamped > 0.01 { 3.0 } else { 0.0 });
                        if fill_w > 0.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                rect.min,
                                egui::vec2(fill_w, rect.height()),
                            );
                            ui.painter()
                                .rect_filled(fill_rect, egui::CornerRadius::same(3), bar_col);
                        }
                    }
                }
            },
        )
        .response;

    if !hover_text.is_empty() {
        resp.on_hover_text(hover_text);
    }
}