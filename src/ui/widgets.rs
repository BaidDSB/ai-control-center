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

        let (chev_rect, _) =
            ui.allocate_exact_size(egui::vec2(12.0, inner.height()), egui::Sense::hover());
        paint_chevron(
            ui.painter(),
            chev_rect.center(),
            3.3,
            is_open,
            if is_open { pal.accent } else { pal.muted },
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

thread_local! {
    static INSPECTOR_SEARCH_STATE: std::cell::RefCell<(String, usize)> =
        const { std::cell::RefCell::new((String::new(), 0)) };
}

pub(crate) fn set_inspector_search_query(_ctx: &egui::Context, query: &str) {
    let q = query.trim().to_ascii_lowercase();
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        st.0 = q;
        st.1 = 0;
    });
}

pub(crate) fn clear_inspector_search_query(_ctx: &egui::Context) -> usize {
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        let hits = st.1;
        st.0.clear();
        st.1 = 0;
        hits
    })
}

pub(crate) fn active_inspector_search_query(_ctx: &egui::Context) -> String {
    INSPECTOR_SEARCH_STATE.with_borrow(|st| st.0.clone())
}

pub(crate) fn record_inspector_search_hit(_ctx: &egui::Context) {
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        st.1 += 1;
    });
}

pub(crate) fn matches_inspector_search_text(
    query: &str,
    label: &str,
    flag_hint: Option<&str>,
    extra_terms: &[&str],
    tooltip: &str,
) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lbl_l = label.to_ascii_lowercase();
    let flag_l = flag_hint.unwrap_or("").to_ascii_lowercase();
    let tip_l = tooltip.to_ascii_lowercase();
    let extras_l: Vec<String> = extra_terms.iter().map(|s| s.to_ascii_lowercase()).collect();
    trimmed.split_whitespace().all(|tok| {
        lbl_l.contains(tok)
            || flag_l.contains(tok)
            || tip_l.contains(tok)
            || extras_l.iter().any(|e| e.contains(tok))
    })
}

pub(crate) fn property_row_unfiltered(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.43).clamp(135.0, (total_w * 0.50).max(240.0));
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

pub(crate) fn property_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let q = active_inspector_search_query(ui.ctx());
    if !q.is_empty() {
        if !matches_inspector_search_text(&q, label, flag_hint, &[], tooltip) {
            return;
        }
        record_inspector_search_hit(ui.ctx());
    }
    property_row_unfiltered(ui, pal, label, flag_hint, tooltip, add_control);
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
                    12.0
                } else {
                    6.0
                };
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, bar_h), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    if let Some(samples) = history
                        && samples.len() >= 2
                    {
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(4), pal.well_bg);
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(4),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let n = (samples.len() - 1) as f32;
                        let base_y = rect.bottom() - 1.0;
                        let pts: Vec<egui::Pos2> = samples
                            .iter()
                            .enumerate()
                            .map(|(idx, &v)| {
                                let x = rect.left() + 1.5 + (idx as f32 / n) * (rect.width() - 3.0);
                                let y = base_y - v.clamp(0.0, 1.0) * (rect.height() - 3.0);
                                egui::pos2(x, y)
                            })
                            .collect();

                        // Smooth translucent gradient underlay (egui::Mesh, zero idle CPU)
                        let mut mesh = egui::Mesh::default();
                        let top_col = egui::Color32::from_rgba_unmultiplied(
                            bar_col.r(),
                            bar_col.g(),
                            bar_col.b(),
                            if pal.is_light { 72 } else { 88 },
                        );
                        let bot_col = egui::Color32::from_rgba_unmultiplied(
                            bar_col.r(),
                            bar_col.g(),
                            bar_col.b(),
                            4,
                        );
                        for (i, p) in pts.iter().enumerate() {
                            let ti = mesh.vertices.len() as u32;
                            mesh.colored_vertex(*p, top_col);
                            mesh.colored_vertex(egui::pos2(p.x, base_y), bot_col);
                            if i > 0 {
                                let prev_t = ti - 2;
                                let prev_b = ti - 1;
                                mesh.add_triangle(prev_t, prev_b, ti);
                                mesh.add_triangle(prev_b, ti + 1, ti);
                            }
                        }
                        ui.painter().add(egui::Shape::mesh(mesh));
                        let last_pt = pts.last().copied();
                        ui.painter()
                            .add(egui::Shape::line(pts, egui::Stroke::new(1.5, bar_col)));
                        if let Some(lp) = last_pt {
                            ui.painter().circle_filled(lp, 2.0, bar_col);
                        }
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
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(3),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let inner_w = (rect.width() - 2.0).max(0.0);
                        let fill_w =
                            (inner_w * clamped).max(if clamped > 0.01 { 4.0 } else { 0.0 });
                        if fill_w > 0.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                egui::pos2(rect.left() + 1.0, rect.top() + 1.0),
                                egui::vec2(fill_w.min(inner_w), (rect.height() - 2.0).max(2.0)),
                            );
                            ui.painter()
                                .rect_filled(fill_rect, egui::CornerRadius::same(2), bar_col);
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
    let q = active_inspector_search_query(ui.ctx());
    if !q.is_empty() {
        if !matches_inspector_search_text(&q, label, flag_hint, &[], tooltip) {
            return;
        }
        record_inspector_search_hit(ui.ctx());
    }
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.31).clamp(125.0, (total_w * 0.40).max(210.0));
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

/// Bespoke macOS / Linear collapsible card for Inspector sections (edge-to-edge rows, painted chevron).
pub(crate) fn inspector_section(
    ui: &mut egui::Ui,
    pal: UiPalette,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    inspector_section_with_badge(ui, pal, id_salt, title, default_open, None, add_body);
}

/// Collapsible Inspector section with an optional right-aligned status pill (e.g. "Active" or "3 tuned").
pub(crate) fn inspector_section_with_badge(
    ui: &mut egui::Ui,
    pal: UiPalette,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    default_open: bool,
    badge: Option<(&str, egui::Color32)>,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    let state_id = ui.make_persistent_id(("cc_insp_sec_open", &id_salt));
    let search_active = !active_inspector_search_query(ui.ctx()).is_empty();
    let stored_open = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(state_id).unwrap_or(default_open));
    let mut is_open = if search_active { true } else { stored_open };

    recessed_subcard(ui, pal, |ui| {
        let w = ui.available_width().max(220.0);
        ui.set_min_width(w);

        let (hdr_rect, hdr_resp) =
            ui.allocate_exact_size(egui::vec2(w, 22.0), egui::Sense::click());
        if hdr_resp.clicked() && !search_active {
            is_open = !is_open;
            ui.ctx().data_mut(|d| d.insert_temp(state_id, is_open));
        }

        if ui.is_rect_visible(hdr_rect) {
            let hovered = hdr_resp.hovered();
            let hov_t = ui
                .ctx()
                .animate_bool_with_time(state_id.with("hov"), hovered, 0.08);
            if hov_t > 0.02 {
                let wash = if pal.is_oled {
                    egui::Color32::from_rgba_unmultiplied(
                        pal.accent.r(),
                        pal.accent.g(),
                        pal.accent.b(),
                        (hov_t * 24.0) as u8,
                    )
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        pal.row_hover.r(),
                        pal.row_hover.g(),
                        pal.row_hover.b(),
                        (hov_t * 170.0) as u8,
                    )
                };
                ui.painter().rect_filled(
                    hdr_rect.expand2(egui::vec2(2.0, 1.0)),
                    egui::CornerRadius::same(5),
                    wash,
                );
            }

            let dot_col = if is_open || badge.is_some() {
                badge.map(|(_, c)| c).unwrap_or(pal.accent)
            } else {
                pal.muted
            };
            ui.painter().circle_filled(
                egui::pos2(hdr_rect.left() + 5.0, hdr_rect.center().y),
                2.2,
                dot_col,
            );

            let title_col = if is_open || hovered {
                pal.text
            } else {
                pal.muted
            };
            let g = ui.painter().layout_no_wrap(
                title.to_string(),
                egui::FontId::new(11.5, semibold_family()),
                title_col,
            );
            ui.painter().galley(
                egui::pos2(hdr_rect.left() + 13.0, hdr_rect.center().y - g.size().y * 0.5),
                g,
                title_col,
            );

            if let Some((b_txt, b_col)) = badge {
                let bg_gal = ui.painter().layout_no_wrap(
                    b_txt.to_string(),
                    egui::FontId::new(9.5, semibold_family()),
                    b_col,
                );
                let bw = bg_gal.size().x + 12.0;
                let bh = 16.0;
                let br = egui::Rect::from_min_size(
                    egui::pos2(hdr_rect.right() - 20.0 - bw, hdr_rect.center().y - bh * 0.5),
                    egui::vec2(bw, bh),
                );
                let bfill = if pal.is_oled {
                    egui::Color32::BLACK
                } else {
                    egui::Color32::from_rgba_unmultiplied(b_col.r(), b_col.g(), b_col.b(), 26)
                };
                ui.painter().rect_filled(br, egui::CornerRadius::same(8), bfill);
                ui.painter().rect_stroke(
                    br,
                    egui::CornerRadius::same(8),
                    egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(b_col.r(), b_col.g(), b_col.b(), 150),
                    ),
                    egui::StrokeKind::Inside,
                );
                ui.painter().galley(
                    egui::pos2(br.center().x - bg_gal.size().x * 0.5, br.center().y - bg_gal.size().y * 0.5),
                    bg_gal,
                    b_col,
                );
            }

            let chev_col = if hovered || is_open {
                pal.accent
            } else {
                pal.muted
            };
            paint_chevron(
                ui.painter(),
                egui::pos2(hdr_rect.right() - 8.0, hdr_rect.center().y),
                3.4,
                is_open,
                chev_col,
            );
        }

        if is_open {
            let div_col = if pal.is_oled {
                pal.card_border
            } else if pal.is_light {
                egui::Color32::from_rgba_unmultiplied(31, 29, 26, 22)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16)
            };
            ui.add_space(2.0);
            let (div_r, _) =
                ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
            ui.painter().line_segment(
                [
                    egui::pos2(div_r.left() + 2.0, div_r.center().y),
                    egui::pos2(div_r.right() - 2.0, div_r.center().y),
                ],
                egui::Stroke::new(1.0, div_col),
            );
            ui.add_space(4.0);
            add_body(ui);
        }
    });
    ui.add_space(5.0);
}

/// Apple macOS Storage-style segmented Pre-Launch VRAM Estimator bar.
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
    let valid_cap = cap_gb.filter(|&c| c > 0.1);
    let denom = match valid_cap {
        Some(c) => total_gb.max(c),
        None => total_gb.max(1.0),
    };

    let col_w = pal.accent;
    let col_kv = egui::Color32::from_rgb(6, 182, 212); // Cyan
    let col_oh = egui::Color32::from_rgb(245, 158, 11); // Amber

    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Est. VRAM  {approx}{total_gb:.1} GB"))
                        .size(11.5)
                        .family(semibold_family())
                        .color(fit_col),
                )
                .selectable(false),
            );
            if ram_offload_gb >= 0.05 {
                ghost_badge(
                    ui,
                    pal,
                    egui::Color32::from_rgb(168, 85, 247),
                    &format!("RAM {ram_offload_gb:.1} GB"),
                );
            }
            if !fit_tag.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ghost_badge(ui, pal, fit_col, fit_tag);
                });
            }
        });

        ui.add_space(5.0);
        let bar_w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 10.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let track = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                pal.card_bg
            };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(5), track);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(5),
                egui::Stroke::new(1.0, pal.item_border),
                egui::StrokeKind::Inside,
            );

            let mut x = rect.left() + 1.5;
            let max_x = rect.right() - 1.5;
            let usable = (rect.width() - 3.0).max(1.0);
            let gap = 1.5;
            for &(seg_gb, seg_col) in &[(weights_gb, col_w), (kv_gb, col_kv), (overhead_gb, col_oh)]
            {
                if seg_gb <= 0.0 || x >= max_x {
                    continue;
                }
                let raw_w = (seg_gb / denom) as f32 * usable;
                let seg_w = (raw_w - gap).clamp(3.0, (max_x - x).max(0.0));
                let srect = egui::Rect::from_min_max(
                    egui::pos2(x, rect.top() + 1.5),
                    egui::pos2((x + seg_w).min(max_x), rect.bottom() - 1.5),
                );
                ui.painter()
                    .rect_filled(srect, egui::CornerRadius::same(3), seg_col);
                x = (x + seg_w + gap).min(max_x);
            }

            // Local GPU capacity ceiling tick when total exceeds local VRAM
            if let Some(c) = valid_cap
                && total_gb > c + 0.05
            {
                let tick_x = rect.left() + 1.5 + ((c / denom) as f32 * usable);
                let tick_col = if pal.is_light {
                    egui::Color32::from_rgb(31, 29, 26)
                } else {
                    egui::Color32::WHITE
                };
                ui.painter().line_segment(
                    [
                        egui::pos2(tick_x, rect.top() - 1.0),
                        egui::pos2(tick_x, rect.bottom() + 1.0),
                    ],
                    egui::Stroke::new(1.6, tick_col),
                );
            }
        }

        // Apple Storage-style dot legend row
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for &(lbl, val, col) in &[
                ("Weights", weights_gb, col_w),
                ("KV Cache", kv_gb, col_kv),
                ("Compute Buf", overhead_gb, col_oh),
            ] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (drect, _) =
                        ui.allocate_exact_size(egui::vec2(7.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.0, col);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{lbl} {val:.1} GB"))
                                .size(9.8)
                                .monospace()
                                .color(pal.muted),
                        )
                        .selectable(false),
                    );
                });
            }
        });
    });
}

/// Crisp painted vector chevron (right-pointing when closed, down-pointing when open).
pub(crate) fn paint_chevron(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    open: bool,
    color: egui::Color32,
) {
    let st = egui::Stroke::new(1.6, color);
    if open {
        let p1 = egui::pos2(center.x - size, center.y - size * 0.45);
        let p2 = egui::pos2(center.x, center.y + size * 0.55);
        let p3 = egui::pos2(center.x + size, center.y - size * 0.45);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    } else {
        let p1 = egui::pos2(center.x - size * 0.45, center.y - size);
        let p2 = egui::pos2(center.x + size * 0.55, center.y);
        let p3 = egui::pos2(center.x - size * 0.45, center.y + size);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    }
}

/// Paints an Apple-style sliding capsule switch inside `rect` with 90ms smooth transition (0% idle CPU).
pub(crate) fn paint_capsule_switch(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    pal: UiPalette,
    on: bool,
    active_col: egui::Color32,
    hovered: bool,
) {
    let t = ui.ctx().animate_bool_with_time(id, on, 0.09);
    let r = (rect.height() * 0.5).round() as u8;

    let track_fill = if pal.is_oled {
        if t > 0.05 {
            egui::Color32::from_rgba_unmultiplied(
                active_col.r(),
                active_col.g(),
                active_col.b(),
                (t * 48.0) as u8,
            )
        } else {
            egui::Color32::BLACK
        }
    } else {
        let off_track = if pal.is_light {
            egui::Color32::from_rgb(206, 197, 182)
        } else {
            egui::Color32::from_rgb(48, 53, 66)
        };
        blend_color(off_track, active_col, t)
    };

    let track_stroke = if pal.is_oled {
        if on {
            active_col
        } else if hovered {
            pal.muted
        } else {
            pal.item_border
        }
    } else if hovered {
        active_col
    } else {
        blend_color(pal.item_border, active_col, t * 0.5)
    };

    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(r), track_fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(r),
        egui::Stroke::new(if pal.is_oled && on { 1.25 } else { 1.0 }, track_stroke),
        egui::StrokeKind::Inside,
    );

    let pad = 2.5;
    let thumb_r = (rect.height() * 0.5 - pad).max(4.0);
    let min_x = rect.left() + pad + thumb_r;
    let max_x = rect.right() - pad - thumb_r;
    let cx = egui::lerp(min_x..=max_x, t);
    let thumb_center = egui::pos2(cx, rect.center().y);

    let thumb_col = if pal.is_oled {
        if on { active_col } else { pal.muted }
    } else {
        egui::Color32::WHITE
    };
    if !pal.is_oled {
        ui.painter().circle_filled(
            egui::pos2(cx, rect.center().y + 0.8),
            thumb_r,
            egui::Color32::from_black_alpha(38),
        );
    }
    ui.painter().circle_filled(thumb_center, thumb_r, thumb_col);
}

/// Standalone Apple-style animated capsule toggle switch (30x16 px).
pub(crate) fn capsule_toggle(
    ui: &mut egui::Ui,
    pal: UiPalette,
    value: &mut bool,
) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(30.0, 16.0), egui::Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        paint_capsule_switch(ui, rect, resp.id, pal, *value, pal.accent, resp.hovered());
    }
    resp
}

/// Self-contained labeled capsule toggle (reads Label -> [Capsule] even inside right-to-left rows).
pub(crate) fn capsule_toggle_labeled(
    ui: &mut egui::Ui,
    pal: UiPalette,
    value: &mut bool,
    label: &str,
) -> egui::Response {
    let g = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(10.8),
        if *value { pal.text } else { pal.muted },
    );
    let total_w = g.size().x + 6.0 + 30.0;
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(total_w, 18.0), egui::Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let lbl_col = if *value || resp.hovered() {
            pal.text
        } else {
            pal.muted
        };
        let g2 = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(10.8),
            lbl_col,
        );
        ui.painter().galley(
            egui::pos2(rect.left(), rect.center().y - g2.size().y * 0.5),
            g2,
            lbl_col,
        );
        let cap_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 15.0, rect.center().y),
            egui::vec2(30.0, 16.0),
        );
        paint_capsule_switch(ui, cap_rect, resp.id, pal, *value, pal.accent, resp.hovered());
    }
    resp
}

/// Sleek Hero Launch Pill (clean centered label, OLED & Sequoia Dark/Light tuned).
pub(crate) fn hero_launch_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
) -> egui::Response {
    let font = egui::FontId::new(11.2, semibold_family());
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), pal.text);
    let w = (g.size().x + 26.0).clamp(150.0, 255.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 25.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hero_hov"), hovered, 0.08);
        let fill = if pal.is_oled {
            if hov_t > 0.02 {
                egui::Color32::from_rgba_unmultiplied(
                    pal.accent.r(),
                    pal.accent.g(),
                    pal.accent.b(),
                    (hov_t * 36.0) as u8,
                )
            } else {
                egui::Color32::BLACK
            }
        } else {
            blend_color(pal.accent, egui::Color32::WHITE, 0.08 * hov_t)
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(7), fill);
        if pal.is_oled {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.35 + 0.25 * hov_t, pal.accent),
                egui::StrokeKind::Inside,
            );
        } else {
            let top_y = rect.top() + 1.0;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + 7.0, top_y),
                    egui::pos2(rect.right() - 7.0, top_y),
                ],
                egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 75)),
            );
        }

        let fg = if pal.is_oled {
            pal.accent
        } else {
            pal.accent_text
        };
        let g2 = ui.painter().layout_no_wrap(label.to_string(), font, fg);
        ui.painter().galley(
            egui::pos2(
                rect.center().x - g2.size().x * 0.5,
                rect.center().y - g2.size().y * 0.5,
            ),
            g2,
            fg,
        );
    }
    resp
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MiniIcon {
    Left,
    Right,
    Close,
}

/// Crisp painted vector micro-button (arrows and close icon) replacing raw ASCII `<` `>` `X` buttons.
pub(crate) fn mini_icon_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    icon: MiniIcon,
    danger: bool,
    hover_text: &str,
) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(19.0, 19.0), egui::Sense::click());
    if !hover_text.is_empty() {
        resp = resp.on_hover_text(hover_text);
    }
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("mini_hov"), hovered, 0.08);
        let active_col = if danger {
            egui::Color32::from_rgb(239, 68, 68)
        } else {
            pal.accent
        };
        let fill = if pal.is_oled {
            if hov_t > 0.02 {
                egui::Color32::from_rgba_unmultiplied(
                    active_col.r(),
                    active_col.g(),
                    active_col.b(),
                    (hov_t * 34.0) as u8,
                )
            } else {
                egui::Color32::BLACK
            }
        } else if hov_t > 0.02 {
            super::theme::blend_color(pal.btn_idle, active_col, 0.16 * hov_t)
        } else {
            pal.btn_idle
        };
        let border = if hovered { active_col } else { pal.item_border };
        let fg = if hovered {
            active_col
        } else if danger {
            super::theme::blend_color(pal.muted, active_col, 0.55)
        } else {
            pal.text
        };

        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(5), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(5),
            egui::Stroke::new(if hovered { 1.15 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let c = rect.center();
        let stroke = egui::Stroke::new(1.5, fg);
        match icon {
            MiniIcon::Left => {
                ui.painter().line_segment(
                    [egui::pos2(c.x + 1.8, c.y - 3.6), egui::pos2(c.x - 2.0, c.y)],
                    stroke,
                );
                ui.painter().line_segment(
                    [egui::pos2(c.x - 2.0, c.y), egui::pos2(c.x + 1.8, c.y + 3.6)],
                    stroke,
                );
            }
            MiniIcon::Right => {
                ui.painter().line_segment(
                    [egui::pos2(c.x - 1.8, c.y - 3.6), egui::pos2(c.x + 2.0, c.y)],
                    stroke,
                );
                ui.painter().line_segment(
                    [egui::pos2(c.x + 2.0, c.y), egui::pos2(c.x - 1.8, c.y + 3.6)],
                    stroke,
                );
            }
            MiniIcon::Close => {
                let d = 3.1;
                ui.painter().line_segment(
                    [egui::pos2(c.x - d, c.y - d), egui::pos2(c.x + d, c.y + d)],
                    stroke,
                );
                ui.painter().line_segment(
                    [egui::pos2(c.x + d, c.y - d), egui::pos2(c.x - d, c.y + d)],
                    stroke,
                );
            }
        }
    }
    resp
}

/// Sleek Routing Set selector pill with integrated count micro-badge.
pub(crate) fn routing_set_pill(
    ui: &mut egui::Ui,
    pal: UiPalette,
    name: &str,
    count: usize,
    active: bool,
    hover_text: &str,
) -> egui::Response {
    let name_font = egui::FontId::new(11.0, super::fonts::semibold_family());
    let cnt_font = egui::FontId::new(9.5, egui::FontFamily::Monospace);
    let g_name = ui
        .painter()
        .layout_no_wrap(name.to_string(), name_font.clone(), pal.text);
    let g_cnt = ui
        .painter()
        .layout_no_wrap(count.to_string(), cnt_font.clone(), pal.text);

    let cnt_pill_w = (g_cnt.size().x + 8.0).max(16.0);
    let total_w = g_name.size().x + 16.0 + 6.0 + cnt_pill_w + 4.0;
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(total_w, 24.0), egui::Sense::click());
    if !hover_text.is_empty() {
        resp = resp.on_hover_text(hover_text);
    }

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("rset_hov"), hovered, 0.08);
        let fill = if pal.is_oled {
            if hovered && !active {
                egui::Color32::from_rgba_unmultiplied(
                    pal.accent.r(),
                    pal.accent.g(),
                    pal.accent.b(),
                    (hov_t * 24.0) as u8,
                )
            } else {
                egui::Color32::BLACK
            }
        } else if active {
            super::theme::blend_color(pal.accent, egui::Color32::WHITE, 0.06 * hov_t)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };

        let border = if active {
            pal.accent
        } else if hovered {
            super::theme::blend_color(pal.item_border, pal.accent, 0.65)
        } else {
            pal.item_border
        };

        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(8), fill);
        if pal.is_oled || !active {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(8),
                egui::Stroke::new(if active { 1.35 } else { 1.0 }, border),
                egui::StrokeKind::Inside,
            );
        } else {
            let y = rect.top() + 1.0;
            ui.painter().line_segment(
                [egui::pos2(rect.left() + 7.0, y), egui::pos2(rect.right() - 7.0, y)],
                egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
            );
        }

        let fg = if active {
            if pal.is_oled {
                pal.accent
            } else {
                pal.accent_text
            }
        } else if hovered || pal.is_oled {
            pal.text
        } else {
            pal.btn_idle_text
        };
        let gn = ui
            .painter()
            .layout_no_wrap(name.to_string(), name_font, fg);
        ui.painter().galley(
            egui::pos2(rect.left() + 9.0, rect.center().y - gn.size().y * 0.5),
            gn,
            fg,
        );

        let cnt_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - cnt_pill_w - 5.0, rect.center().y - 7.5),
            egui::vec2(cnt_pill_w, 15.0),
        );
        let cnt_bg = if pal.is_oled {
            egui::Color32::BLACK
        } else if active {
            egui::Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 36)
        } else {
            pal.well_bg
        };
        ui.painter()
            .rect_filled(cnt_rect, egui::CornerRadius::same(7), cnt_bg);
        if pal.is_oled {
            ui.painter().rect_stroke(
                cnt_rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(
                    1.0,
                    if active {
                        pal.accent
                    } else {
                        pal.item_border
                    },
                ),
                egui::StrokeKind::Inside,
            );
        }
        let cnt_fg = if active { fg } else { pal.muted };
        let gc = ui
            .painter()
            .layout_no_wrap(count.to_string(), cnt_font, cnt_fg);
        ui.painter().galley(
            egui::pos2(
                cnt_rect.center().x - gc.size().x * 0.5,
                cnt_rect.center().y - gc.size().y * 0.5,
            ),
            gc,
            cnt_fg,
        );
    }
    resp
}

pub(crate) struct LinkedChipSpec<'a> {
    pub label: &'a str,
    pub engine_label: &'a str,
    pub engine_color: egui::Color32,
    pub is_default: bool,
    pub is_init: bool,
    pub is_selected: bool,
    pub edit_mode: bool,
    pub use_rpc: bool,
    pub rpc_online: bool,
    pub rpc_strict: bool,
    pub has_pair: bool,
    pub hover_tip: &'a str,
}

/// Bespoke Routing Set linked-model chip with 5px engine dot and micro-pills for Default / 1st / RPC.
pub(crate) fn linked_model_chip(
    ui: &mut egui::Ui,
    pal: UiPalette,
    spec: &LinkedChipSpec<'_>,
) -> egui::Response {
    let title_font = egui::FontId::new(11.3, super::fonts::semibold_family());
    let sub_font = egui::FontId::new(9.8, egui::FontFamily::Proportional);
    let badge_font = egui::FontId::new(8.8, super::fonts::semibold_family());

    let g_title = ui
        .painter()
        .layout_no_wrap(spec.label.to_string(), title_font.clone(), pal.text);
    let g_eng = ui
        .painter()
        .layout_no_wrap(spec.engine_label.to_string(), sub_font.clone(), spec.engine_color);

    let init_w = if spec.is_init { 26.0 } else { 0.0 };
    let def_w = if spec.is_default { 10.0 } else { 0.0 };
    let row1_w = def_w + g_title.size().x + if spec.is_init { 6.0 + init_w } else { 0.0 };

    let rpc_txt = if !spec.use_rpc {
        ""
    } else if spec.has_pair {
        if spec.rpc_online {
            "RPC \u{21C4} Local"
        } else {
            "Local (Twin)"
        }
    } else if spec.rpc_strict {
        "RPC*"
    } else {
        "RPC"
    };
    let g_rpc = if rpc_txt.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(rpc_txt.to_string(), badge_font.clone(), pal.text),
        )
    };
    let rpc_w = g_rpc.as_ref().map(|g| g.size().x + 12.0).unwrap_or(0.0);
    let row2_w = 10.0 + g_eng.size().x + if rpc_w > 0.0 { 7.0 + rpc_w } else { 0.0 };

    let w = row1_w.max(row2_w) + 18.0;
    let h = 38.0;
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    if !spec.hover_tip.is_empty() {
        resp = resp.on_hover_text(spec.hover_tip);
    }

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("lchip_hov"), hovered, 0.08);
        let init_col = if spec.edit_mode {
            pal.edit_hl
        } else {
            pal.accent
        };

        let fill = if pal.is_oled {
            if hovered {
                egui::Color32::from_rgba_unmultiplied(
                    spec.engine_color.r(),
                    spec.engine_color.g(),
                    spec.engine_color.b(),
                    (hov_t * 20.0) as u8,
                )
            } else {
                egui::Color32::BLACK
            }
        } else if spec.is_selected {
            pal.item_sel_bg
        } else if hovered {
            pal.row_hover
        } else {
            pal.well_bg
        };

        let stroke = if spec.is_init {
            egui::Stroke::new(1.75, init_col)
        } else if spec.is_selected {
            egui::Stroke::new(1.35, pal.item_sel_border)
        } else if hovered {
            egui::Stroke::new(1.15, spec.engine_color)
        } else {
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(
                    spec.engine_color.r(),
                    spec.engine_color.g(),
                    spec.engine_color.b(),
                    if pal.is_oled { 145 } else { 115 },
                ),
            )
        };

        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(8), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            stroke,
            egui::StrokeKind::Inside,
        );

        // Row 1: optional default indicator dot + alias + optional 1st micro-pill
        let mut x1 = rect.left() + 9.0;
        let y1 = rect.top() + 12.0;
        if spec.is_default {
            ui.painter().circle_filled(
                egui::pos2(x1 + 2.5, y1),
                2.5,
                if spec.is_init { init_col } else { pal.muted },
            );
            x1 += 9.5;
        }
        let gt = ui
            .painter()
            .layout_no_wrap(spec.label.to_string(), title_font, pal.text);
        ui.painter()
            .galley(egui::pos2(x1, y1 - gt.size().y * 0.5), gt, pal.text);

        if spec.is_init {
            let b_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 8.0 - 24.0, y1 - 7.0),
                egui::vec2(24.0, 14.0),
            );
            let b_fill = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                init_col
            };
            let b_fg = if pal.is_oled {
                init_col
            } else {
                super::theme::contrast_on(init_col)
            };
            ui.painter()
                .rect_filled(b_rect, egui::CornerRadius::same(7), b_fill);
            if pal.is_oled {
                ui.painter().rect_stroke(
                    b_rect,
                    egui::CornerRadius::same(7),
                    egui::Stroke::new(1.0, init_col),
                    egui::StrokeKind::Inside,
                );
            }
            let g1 = ui
                .painter()
                .layout_no_wrap("1st".to_string(), badge_font.clone(), b_fg);
            ui.painter().galley(
                egui::pos2(
                    b_rect.center().x - g1.size().x * 0.5,
                    b_rect.center().y - g1.size().y * 0.5,
                ),
                g1,
                b_fg,
            );
        }

        // Row 2: 5px engine-color dot + clean engine label + optional RPC micro-pill
        let y2 = rect.bottom() - 10.5;
        let dot_c = egui::pos2(rect.left() + 11.5, y2);
        ui.painter().circle_filled(
            dot_c,
            4.5,
            egui::Color32::from_rgba_unmultiplied(
                spec.engine_color.r(),
                spec.engine_color.g(),
                spec.engine_color.b(),
                42,
            ),
        );
        ui.painter().circle_filled(dot_c, 2.5, spec.engine_color);

        let ge = ui.painter().layout_no_wrap(
            spec.engine_label.to_string(),
            sub_font,
            if pal.is_light {
                super::theme::blend_color(pal.text, spec.engine_color, 0.55)
            } else {
                spec.engine_color
            },
        );
        let eng_x = rect.left() + 19.0;
        let eng_right = eng_x + ge.size().x;
        ui.painter()
            .galley(egui::pos2(eng_x, y2 - ge.size().y * 0.5), ge, spec.engine_color);

        if let Some(g_r) = g_rpc {
            let rpc_col = if spec.rpc_online {
                if pal.is_light {
                    egui::Color32::from_rgb(14, 124, 78)
                } else {
                    egui::Color32::from_rgb(52, 211, 153)
                }
            } else if spec.has_pair {
                if pal.is_light {
                    egui::Color32::from_rgb(8, 120, 145)
                } else {
                    egui::Color32::from_rgb(34, 211, 238)
                }
            } else {
                pal.muted
            };
            let pr_w = g_r.size().x + 10.0;
            let pr = egui::Rect::from_min_size(
                egui::pos2((eng_right + 6.0).min(rect.right() - 8.0 - pr_w), y2 - 6.5),
                egui::vec2(pr_w, 13.0),
            );
            let pr_fill = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                egui::Color32::from_rgba_unmultiplied(rpc_col.r(), rpc_col.g(), rpc_col.b(), 26)
            };
            ui.painter()
                .rect_filled(pr, egui::CornerRadius::same(6), pr_fill);
            ui.painter().rect_stroke(
                pr,
                egui::CornerRadius::same(6),
                egui::Stroke::new(
                    0.9,
                    egui::Color32::from_rgba_unmultiplied(rpc_col.r(), rpc_col.g(), rpc_col.b(), 145),
                ),
                egui::StrokeKind::Inside,
            );
            let gr2 = ui
                .painter()
                .layout_no_wrap(rpc_txt.to_string(), badge_font, rpc_col);
            ui.painter().galley(
                egui::pos2(
                    pr.center().x - gr2.size().x * 0.5,
                    pr.center().y - gr2.size().y * 0.5,
                ),
                gr2,
                rpc_col,
            );
        }
    }
    resp
}