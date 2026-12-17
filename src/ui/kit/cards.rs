//! MODULE: src/ui/kit/cards.rs
//! OWNS: Exact v1.9.0 WinUI 3 / Fluent 2 cards, recessed subcards, ghost badges, status pills & disclosures.
//! DEPENDS_ON: eframe::egui, ui::kit::{fonts, theme}
//! INVARIANTS: Pure rendering primitives; OLED stays #000000 with crisp 1px outlines.
//! TESTS: tests/ui_kit_tests.rs

use super::fonts::semibold_family;
use super::theme::{Palette, blend_color, contrast_text_on};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, InnerResponse, Layout, Margin, Pos2, Rect,
    Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

pub fn paint_chevron(painter: &egui::Painter, center: Pos2, size: f32, open: bool, color: Color32) {
    let st = Stroke::new(1.6, color);
    if open {
        let p1 = Pos2::new(center.x - size, center.y - size * 0.45);
        let p2 = Pos2::new(center.x, center.y + size * 0.55);
        let p3 = Pos2::new(center.x + size, center.y - size * 0.45);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    } else {
        let p1 = Pos2::new(center.x - size * 0.45, center.y - size);
        let p2 = Pos2::new(center.x + size * 0.55, center.y);
        let p3 = Pos2::new(center.x - size * 0.45, center.y + size);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    }
}

pub fn elevated_card_frame(pal: &Palette) -> Frame {
    let shadow = if pal.is_oled {
        Shadow::NONE
    } else {
        Shadow { offset: [0, 2], blur: 10, spread: 0, color: pal.shadow_color }
    };
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 8))
        .shadow(shadow)
}

pub fn elevated_card<R>(
    ui: &mut Ui,
    pal: &Palette,
    border_override: Option<Color32>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let border = border_override.unwrap_or(pal.border);
    let resp = elevated_card_frame(pal)
        .stroke(Stroke::new(1.0, border))
        .show(ui, add_contents);
    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 1.0;
        ui.painter().line_segment(
            [Pos2::new(r.left() + 10.0, y), Pos2::new(r.right() - 10.0, y)],
            Stroke::new(1.0, pal.card_top_hl),
        );
    }
    resp
}

pub fn recessed_card_frame(pal: &Palette) -> Frame {
    let sub_border = if pal.is_oled { pal.border } else { blend_color(pal.bg_recessed, pal.border, 0.65) };
    Frame::NONE
        .fill(pal.bg_recessed)
        .stroke(Stroke::new(1.0, sub_border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 6))
}

pub fn strip_card_frame(pal: &Palette) -> Frame {
    let shadow = if pal.is_oled {
        Shadow::NONE
    } else {
        Shadow { offset: [0, 1], blur: 6, spread: 0, color: pal.shadow_color }
    };
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(9, 4))
        .shadow(shadow)
}

pub fn compact_strip_card(
    ui: &mut Ui,
    pal: &Palette,
    border_override: Option<Color32>,
    add_contents: impl FnOnce(&mut Ui),
) {
    let resp = strip_card_frame(pal)
        .stroke(Stroke::new(1.0, border_override.unwrap_or(pal.border)))
        .show(ui, add_contents);
    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 1.0;
        ui.painter().line_segment(
            [Pos2::new(r.left() + 9.0, y), Pos2::new(r.right() - 9.0, y)],
            Stroke::new(1.0, pal.card_top_hl),
        );
    }
}

/// Exact v1.9.0 `ghost_badge`: #000000 fill + colored 1px stroke on OLED; soft tint on Grey/Light.
pub fn pill_badge(ui: &mut Ui, pal: &Palette, text: &str, color: Color32) {
    let fill = if pal.is_oled {
        Color32::BLACK
    } else {
        blend_color(pal.bg_card, color, if pal.is_light { 0.14 } else { 0.16 })
    };
    let stroke_col = if pal.is_oled { color } else { blend_color(pal.border, color, 0.55) };
    let txt_col = if pal.is_light {
        blend_color(Color32::from_rgb(24, 20, 16), color, 0.70)
    } else {
        blend_color(Color32::WHITE, color, 0.65)
    };
    Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke_col))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(text).size(9.5).family(semibold_family()).color(txt_col),
                )
                .selectable(false),
            );
        });
}

/// Clickable v1.9.0 OrbStack-style service status pill with halo dot.
pub fn status_dot_pill_btn(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    active: bool,
    dot_color: Color32,
    tooltip: &str,
) -> Response {
    let font = FontId::new(11.0, semibold_family());
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal.text_primary);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new((g.size().x + 26.0).max(60.0), 22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hover_t = ui.ctx().animate_bool_with_time(ui.make_persistent_id(("cc_sdp", label)), hovered, 0.08);
        let fill = if pal.is_oled {
            Color32::BLACK
        } else if active {
            blend_color(pal.bg_card, dot_color, 0.13 + 0.05 * hover_t)
        } else {
            blend_color(pal.btn_idle, pal.bg_hover, hover_t)
        };
        let border = if active {
            if pal.is_oled { dot_color } else { blend_color(pal.item_border, dot_color, 0.65) }
        } else if hover_t > 0.05 {
            blend_color(pal.item_border, pal.accent, hover_t)
        } else {
            pal.item_border
        };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(if active || hovered { 1.15 } else { 1.0 }, border), StrokeKind::Inside);

        let dot = Pos2::new(rect.left() + 10.5, rect.center().y);
        if active {
            let halo = Color32::from_rgba_unmultiplied(dot_color.r(), dot_color.g(), dot_color.b(), if pal.is_light { 58 } else { 78 });
            ui.painter().circle_stroke(dot, 5.2, Stroke::new(1.2, halo));
            ui.painter().circle_filled(dot, 3.2, dot_color);
        } else {
            ui.painter().circle_filled(dot, 2.9, pal.text_muted.linear_multiply(0.50));
        }

        let txt_col = if active || hovered { pal.text_primary } else { pal.text_muted };
        let g2 = ui.painter().layout_no_wrap(label.to_string(), font, txt_col);
        ui.painter().galley(Pos2::new(rect.left() + 20.0, rect.center().y - g2.size().y * 0.5), g2, txt_col);
    }
    if tooltip.is_empty() { resp } else { resp.on_hover_text(tooltip) }
}

pub fn status_dot_pill(ui: &mut Ui, pal: &Palette, label: &str, active: bool, active_color: Color32) {
    let _ = status_dot_pill_btn(ui, pal, label, active, active_color, "");
}

/// Exact v1.9.0 collapsible Inspector section card (dot + semibold title + badge + chevron + hairline).
pub fn section_disclosure(
    ui: &mut Ui,
    pal: &Palette,
    id_salt: &str,
    title: &str,
    badge_text: Option<&str>,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui),
) {
    let state_id = ui.make_persistent_id(("cc_insp_sec", id_salt));
    let mut is_open = ui.ctx().data_mut(|d| d.get_temp::<bool>(state_id).unwrap_or(default_open));

    recessed_card_frame(pal).show(ui, |ui| {
        let w = ui.available_width().max(220.0);
        ui.set_min_width(w);
        let (hdr_rect, hdr_resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
        if hdr_resp.clicked() {
            is_open = !is_open;
            ui.ctx().data_mut(|d| d.insert_temp(state_id, is_open));
        }
        if ui.is_rect_visible(hdr_rect) {
            let hovered = hdr_resp.hovered();
            let hov_t = ui.ctx().animate_bool_with_time(state_id.with("hov"), hovered, 0.08);
            if hov_t > 0.02 {
                let wash = if pal.is_oled {
                    Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), (hov_t * 24.0) as u8)
                } else {
                    Color32::from_rgba_unmultiplied(pal.bg_hover.r(), pal.bg_hover.g(), pal.bg_hover.b(), (hov_t * 170.0) as u8)
                };
                ui.painter().rect_filled(hdr_rect.expand2(Vec2::new(2.0, 1.0)), CornerRadius::same(5), wash);
            }
            let dot_col = if is_open || badge_text.is_some() { pal.accent } else { pal.text_muted };
            ui.painter().circle_filled(Pos2::new(hdr_rect.left() + 5.0, hdr_rect.center().y), 2.2, dot_col);

            let title_col = if is_open || hovered { pal.text_primary } else { pal.text_muted };
            let g = ui.painter().layout_no_wrap(title.to_string(), FontId::new(11.5, semibold_family()), title_col);
            ui.painter().galley(Pos2::new(hdr_rect.left() + 13.0, hdr_rect.center().y - g.size().y * 0.5), g, title_col);

            if let Some(b_txt) = badge_text {
                let bg_gal = ui.painter().layout_no_wrap(b_txt.to_string(), FontId::new(9.5, semibold_family()), pal.accent);
                let bw = bg_gal.size().x + 12.0;
                let br = Rect::from_min_size(Pos2::new(hdr_rect.right() - 20.0 - bw, hdr_rect.center().y - 8.0), Vec2::new(bw, 16.0));
                let bfill = if pal.is_oled { Color32::BLACK } else { Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 26) };
                ui.painter().rect_filled(br, CornerRadius::same(8), bfill);
                ui.painter().rect_stroke(br, CornerRadius::same(8), Stroke::new(1.0, Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 150)), StrokeKind::Inside);
                ui.painter().galley(Pos2::new(br.center().x - bg_gal.size().x * 0.5, br.center().y - bg_gal.size().y * 0.5), bg_gal, pal.accent);
            }
            paint_chevron(ui.painter(), Pos2::new(hdr_rect.right() - 8.0, hdr_rect.center().y), 3.4, is_open, if hovered || is_open { pal.accent } else { pal.text_muted });
        }

        if is_open {
            let div_col = if pal.is_oled { pal.border } else if pal.is_light { Color32::from_rgba_unmultiplied(31, 29, 26, 22) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 16) };
            ui.add_space(2.0);
            let (div_r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
            ui.painter().line_segment([Pos2::new(div_r.left() + 2.0, div_r.center().y), Pos2::new(div_r.right() - 2.0, div_r.center().y)], Stroke::new(1.0, div_col));
            ui.add_space(4.0);
            add_body(ui);
        }
    });
    ui.add_space(5.0);
}

/// Exact v1.9.0 `accordion_group_header`: 28px borderless Fluent row + 3px left accent rail + count badge.
pub fn accordion_header(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    _subtitle: &str,
    count: usize,
    expanded: bool,
) -> Response {
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hover_t = ui.ctx().animate_bool_with_time(resp.id.with("hov"), hovered, 0.08);
        let accent = if expanded { pal.accent } else { pal.item_border };
        let fill = if pal.is_oled {
            Color32::BLACK
        } else if expanded {
            blend_color(pal.item_sel_bg, pal.bg_hover, 0.25 * hover_t)
        } else if hover_t > 0.02 {
            Color32::from_rgba_unmultiplied(pal.bg_hover.r(), pal.bg_hover.g(), pal.bg_hover.b(), (hover_t * 215.0) as u8)
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        }
        if pal.is_oled && (expanded || hovered) {
            let sc = if expanded { accent } else { blend_color(pal.border, pal.text_muted, 0.55) };
            ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(if expanded { 1.2 } else { 1.0 }, sc), StrokeKind::Inside);
        } else if expanded {
            ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, blend_color(pal.border, accent, 0.45)), StrokeKind::Inside);
        }
        if expanded {
            let bar = Rect::from_min_max(Pos2::new(rect.left() + 3.5, rect.top() + 5.0), Pos2::new(rect.left() + 6.0, rect.bottom() - 5.0));
            ui.painter().rect_filled(bar, CornerRadius::same(2), accent);
        }

        let inner = rect.shrink2(Vec2::new(12.0, 2.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
        let count_str = count.to_string();
        let badge_w = (count_str.len() as f32 * 6.8 + 14.0).max(22.0);
        let text_max_w = (inner.width() - badge_w - 24.0).max(60.0);

        let (chev_rect, _) = child.allocate_exact_size(Vec2::new(12.0, inner.height()), Sense::hover());
        paint_chevron(child.painter(), chev_rect.center(), 3.3, expanded, if expanded { pal.accent } else { pal.text_muted });
        child.add_space(3.0);
        child.allocate_ui_with_layout(Vec2::new(text_max_w, inner.height()), Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(title).size(11.5).family(semibold_family()).color(pal.text_primary)).truncate().selectable(false));
        });
        child.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let txt_col = if pal.is_light && contrast_text_on(pal.accent) != Color32::WHITE {
                blend_color(Color32::from_rgb(36, 32, 27), pal.accent, 0.65)
            } else {
                pal.accent
            };
            let bg = if pal.is_oled { Color32::BLACK } else { blend_color(pal.bg_card, pal.accent, 0.14) };
            Frame::NONE
                .fill(bg)
                .stroke(Stroke::new(1.0, pal.accent))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(&count_str).size(9.5).family(semibold_family()).color(txt_col)).selectable(false));
                });
        });
    }
    resp
}