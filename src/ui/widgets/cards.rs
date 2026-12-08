use super::{active_inspector_search_query, paint_chevron};
use crate::ui::fonts::semibold_family;
use crate::ui::theme::{blend_color, contrast_on, UiPalette};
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

