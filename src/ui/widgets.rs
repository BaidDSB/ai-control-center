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
            blur: 10,
            spread: 0,
            color: pal.shadow_color,
        }
    };
    let resp = egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .shadow(shadow)
        .show(ui, add_contents);

    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 1.0;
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
    let sub_border = if pal.is_oled {
        pal.card_border
    } else {
        blend_color(pal.well_bg, pal.card_border, 0.65)
    };
    egui::Frame::NONE
        .fill(pal.well_bg)
        .stroke(egui::Stroke::new(1.0, sub_border))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(8, 6))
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
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(9.5)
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
    let desired_h = 22.0;
    let font = egui::FontId::new(11.0, semibold_family());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, pal.text);
    let desired_w = (galley.size().x + 26.0).max(60.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, desired_h), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hover_t = ui.ctx().animate_bool_with_time(
            ui.make_persistent_id(("cc_sdp_hov", label)),
            hovered,
            0.08,
        );
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if active {
            blend_color(pal.card_bg, dot_color, 0.13 + 0.05 * hover_t)
        } else {
            blend_color(pal.btn_idle, pal.row_hover, hover_t)
        };
        let border = if active {
            if pal.is_oled {
                dot_color
            } else {
                blend_color(pal.item_border, dot_color, 0.65)
            }
        } else if hover_t > 0.05 {
            blend_color(pal.item_border, pal.accent, hover_t)
        } else {
            pal.item_border
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(if active || hovered { 1.15 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let dot_center = egui::pos2(rect.left() + 10.5, rect.center().y);
        if active {
            let halo = egui::Color32::from_rgba_unmultiplied(
                dot_color.r(),
                dot_color.g(),
                dot_color.b(),
                if pal.is_light { 58 } else { 78 },
            );
            ui.painter()
                .circle_stroke(dot_center, 5.2, egui::Stroke::new(1.2, halo));
            ui.painter().circle_filled(dot_center, 3.2, dot_color);
        } else {
            ui.painter()
                .circle_filled(dot_center, 2.9, pal.muted.linear_multiply(0.50));
        }

        let text_pos = egui::pos2(rect.left() + 20.0, rect.center().y - galley.size().y * 0.5);
        let txt_col = if active || hovered {
            pal.text
        } else {
            pal.muted
        };
        let g2 = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::new(11.0, semibold_family()),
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
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hov"), hovered, 0.08);
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if selected {
            blend_color(pal.item_sel_bg, pal.row_hover, 0.25 * hover_t)
        } else if hover_t > 0.02 {
            egui::Color32::from_rgba_unmultiplied(
                pal.row_hover.r(),
                pal.row_hover.g(),
                pal.row_hover.b(),
                (hover_t * 215.0) as u8,
            )
        } else {
            egui::Color32::TRANSPARENT
        };
        if fill != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(6), fill);
        }
        if pal.is_oled && (selected || hovered) {
            let stroke_col = if selected {
                accent_bar
            } else {
                blend_color(pal.card_border, pal.muted, 0.55)
            };
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(6),
                egui::Stroke::new(if selected { 1.2 } else { 1.0 }, stroke_col),
                egui::StrokeKind::Inside,
            );
        } else if selected {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(6),
                egui::Stroke::new(1.0, blend_color(pal.card_border, accent_bar, 0.45)),
                egui::StrokeKind::Inside,
            );
        }
        if selected {
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 3.5, rect.top() + 5.0),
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

    let resp = fluent_select_row(ui, pal, is_open, accent, 28.0, |ui, inner| {
        let count_str = sub_count.to_string();
        let badge_w = (count_str.len() as f32 * 6.8 + 14.0).max(22.0);
        let text_max_w = (inner.width() - badge_w - 24.0).max(60.0);

        let chevron = if is_open { "v" } else { ">" };
        ui.add(
            egui::Label::new(
                egui::RichText::new(chevron)
                    .size(10.0)
                    .monospace()
                    .color(if is_open { pal.accent } else { pal.muted }),
            )
            .selectable(false),
        );
        ui.add_space(3.0);
        ui.allocate_ui_with_layout(
            egui::vec2(text_max_w, inner.height()),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .size(11.5)
                            .family(semibold_family())
                            .color(pal.text),
                    )
                    .truncate()
                    .selectable(false),
                );
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count_txt_col = if pal.is_light && contrast_on(pal.accent) != egui::Color32::WHITE {
                blend_color(egui::Color32::from_rgb(36, 32, 27), pal.accent, 0.65)
            } else {
                pal.accent
            };
            let count_fill = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                blend_color(pal.card_bg, pal.accent, 0.14)
            };
            egui::Frame::NONE
                .fill(count_fill)
                .stroke(egui::Stroke::new(1.0, pal.accent))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&count_str)
                                .size(9.5)
                                .family(semibold_family())
                                .color(count_txt_col),
                        )
                        .selectable(false),
                    );
                });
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
                            .size(10.5)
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
fn paint_property_label(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(11.0),
            color: pal.text,
            ..Default::default()
        },
    );
    if let Some(flag) = flag_hint
        && !flag.is_empty()
    {
        let chip_bg = if pal.is_oled {
            egui::Color32::TRANSPARENT
        } else if pal.is_light {
            egui::Color32::from_rgba_unmultiplied(31, 29, 26, 13)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11)
        };
        let chip_fg = egui::Color32::from_rgba_unmultiplied(
            pal.muted.r(),
            pal.muted.g(),
            pal.muted.b(),
            if pal.is_light { 195 } else { 175 },
        );
        job.append(
            "  ",
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(9.0),
                color: pal.muted,
                ..Default::default()
            },
        );
        job.append(
            &format!(" {flag} "),
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::monospace(9.2),
                color: chip_fg,
                background: chip_bg,
                ..Default::default()
            },
        );
    }
    let resp = ui.add(egui::Label::new(job).truncate().selectable(false));
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip);
    }
}

fn paint_property_row_chrome(ui: &mut egui::Ui, pal: UiPalette, row_rect: egui::Rect) {
    let hovered = ui.rect_contains_pointer(row_rect);
    if hovered && !pal.is_oled {
        let wash = egui::Color32::from_rgba_unmultiplied(
            pal.row_hover.r(),
            pal.row_hover.g(),
            pal.row_hover.b(),
            if pal.is_light { 120 } else { 95 },
        );
        ui.painter()
            .rect_filled(row_rect.expand2(egui::vec2(2.0, 1.0)), egui::CornerRadius::same(5), wash);
    }
    let hair = if pal.is_oled {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    } else if pal.is_light {
        egui::Color32::from_rgba_unmultiplied(31, 29, 26, 16)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11)
    };
    let y = row_rect.bottom() + 1.5;
    ui.painter().line_segment(
        [
            egui::pos2(row_rect.left() + 4.0, y),
            egui::pos2(row_rect.right() - 4.0, y),
        ],
        egui::Stroke::new(0.8, hair),
    );
}

pub(crate) fn property_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.42).clamp(135.0, 240.0);
    let resp = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                paint_property_label(ui, pal, label, flag_hint, tooltip);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui);
        });
    });
    paint_property_row_chrome(ui, pal, resp.response.rect);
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
/// Multi-widget Blender-style 2-column property row:
/// Option name + monospace flag aligned on the LEFT, multi-widget control group cleanly aligned on the RIGHT half.
pub(crate) fn property_row_wide(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_controls: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.31).clamp(125.0, 210.0);
    let resp = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                paint_property_label(ui, pal, label, flag_hint, tooltip);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_controls(ui);
        });
    });
    paint_property_row_chrome(ui, pal, resp.response.rect);
}

/// Collapsible recessed sub-card for Inspector sections (Blender / Fluent interior panel).
pub(crate) fn inspector_section(
    ui: &mut egui::Ui,
    pal: UiPalette,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        egui::CollapsingHeader::new(
            egui::RichText::new(title)
                .size(11.5)
                .family(semibold_family())
                .color(pal.text),
        )
        .id_salt(id_salt)
        .default_open(default_open)
        .show(ui, |ui| {
            ui.add_space(2.0);
            add_body(ui);
        });
    });
    ui.add_space(4.0);
}

/// Mission Center segmented Pre-Launch VRAM Estimator bar (Weights | KV Cache | Overhead vs GPU capacity).
#[allow(clippy::too_many_arguments)]
pub(crate) fn vram_budget_bar(
    ui: &mut egui::Ui,
    pal: UiPalette,
    weights_gb: f64,
    kv_gb: f64,
    overhead_gb: f64,
    ram_offload_gb: f64,
    cap_gb: Option<f64>,
    is_approximate: bool,
    fit_tag: &str,
    fit_col: egui::Color32,
) {
    let total_gb = weights_gb + kv_gb + overhead_gb;
    let approx = if is_approximate { "~" } else { "" };
    let denom = cap_gb.filter(|&c| c > 0.1).unwrap_or_else(|| total_gb.max(1.0));

    let col_w = pal.accent;
    let col_kv = egui::Color32::from_rgb(6, 182, 212); // Cyan
    let col_oh = egui::Color32::from_rgb(245, 158, 11); // Amber

    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Est. VRAM: {approx}{total_gb:.1} GB"))
                        .size(11.5)
                        .monospace()
                        .color(fit_col),
                )
                .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "(Weights {weights_gb:.1} + KV {kv_gb:.1} + Buf {overhead_gb:.1} GB)"
                    ))
                    .size(10.5)
                    .monospace()
                    .color(pal.muted),
                )
                .selectable(false),
            );
            if ram_offload_gb >= 0.05 {
                ghost_badge(
                    ui,
                    pal,
                    egui::Color32::from_rgb(168, 85, 247),
                    &format!("RAM Offload: {ram_offload_gb:.1} GB"),
                );
            }
            if !fit_tag.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ghost_badge(ui, pal, fit_col, fit_tag);
                });
            }
        });

        ui.add_space(4.0);
        let bar_w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 7.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let track = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                pal.card_bg
            };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(3), track);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.0, pal.item_border),
                egui::StrokeKind::Inside,
            );

            let mut x = rect.left() + 1.0;
            let max_x = rect.right() - 1.0;
            let usable = (rect.width() - 2.0).max(1.0);
            for &(seg_gb, seg_col) in &[(weights_gb, col_w), (kv_gb, col_kv), (overhead_gb, col_oh)] {
                if seg_gb <= 0.0 || x >= max_x {
                    continue;
                }
                let seg_w = ((seg_gb / denom) as f32 * usable).clamp(2.0, max_x - x);
                let srect = egui::Rect::from_min_max(
                    egui::pos2(x, rect.top() + 1.0),
                    egui::pos2((x + seg_w).min(max_x), rect.bottom() - 1.0),
                );
                ui.painter()
                    .rect_filled(srect, egui::CornerRadius::same(2), seg_col);
                x += seg_w;
            }
        }
    });
}

/// Push one normalized [0.0..=1.0] sample into a fixed-cap ring buffer (used by 2.5s telemetry ticks).
pub(crate) fn push_telemetry_sample(buf: &mut Vec<f32>, val: f32, cap: usize) {
    if cap == 0 {
        return;
    }
    if buf.len() >= cap {
        let excess = buf.len() + 1 - cap;
        buf.drain(0..excess);
    }
    buf.push(val.clamp(0.0, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_ring_buffer_caps_and_clamps_samples() {
        let mut buf = Vec::new();
        for i in 0..30 {
            push_telemetry_sample(&mut buf, (i as f32) * 0.1 - 0.5, 24);
        }
        assert_eq!(buf.len(), 24);
        assert!(buf.iter().all(|&v| (0.0..=1.0).contains(&v)));
        assert_eq!(*buf.last().unwrap(), 1.0);
    }
}