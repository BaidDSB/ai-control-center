use crate::ui::fonts::semibold_family;
use crate::ui::theme::{blend_color, contrast_on, UiPalette};
use eframe::egui;

pub(super) fn compact_strip_card(
    ui: &mut egui::Ui,
    pal: UiPalette,
    border_override: Option<egui::Color32>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let border = border_override.unwrap_or(pal.card_border);
    let shadow = if pal.is_oled {
        egui::Shadow::NONE
    } else {
        egui::Shadow {
            offset: [0, 1],
            blur: 6,
            spread: 0,
            color: pal.shadow_color,
        }
    };
    let resp = egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::symmetric(9, 4))
        .shadow(shadow)
        .show(ui, add_contents);

    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 1.0;
        ui.painter().line_segment(
            [egui::pos2(r.left() + 9.0, y), egui::pos2(r.right() - 9.0, y)],
            egui::Stroke::new(1.0, pal.card_top_hl),
        );
    }
}

pub(super) fn tools_dropdown_button(ui: &mut egui::Ui, pal: UiPalette, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(64.0, 21.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if open {
            blend_color(pal.card_bg, pal.accent, 0.16)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };
        let border = if open || hovered {
            pal.accent
        } else {
            pal.item_border
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(if open || hovered { 1.25 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let txt_col = if open {
            pal.accent
        } else if hovered || pal.is_oled {
            pal.text
        } else {
            pal.btn_idle_text
        };
        let g = ui.painter().layout_no_wrap(
            "Tools".to_string(),
            egui::FontId::new(10.5, semibold_family()),
            txt_col,
        );
        let tx = rect.left() + 10.0;
        let ty = rect.center().y - g.size().y * 0.5;
        ui.painter().galley(egui::pos2(tx, ty), g, txt_col);

        let arrow_col = if pal.is_light && contrast_on(pal.accent) != egui::Color32::WHITE {
            blend_color(egui::Color32::from_rgb(36, 32, 27), pal.accent, 0.70)
        } else {
            pal.accent
        };
        let cx = rect.right() - 13.0;
        let cy = rect.center().y;
        let pts = if open {
            vec![
                egui::pos2(cx, cy - 3.5),
                egui::pos2(cx - 4.5, cy + 3.0),
                egui::pos2(cx + 4.5, cy + 3.0),
            ]
        } else {
            vec![
                egui::pos2(cx - 4.5, cy - 2.5),
                egui::pos2(cx + 4.5, cy - 2.5),
                egui::pos2(cx, cy + 4.0),
            ]
        };
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, arrow_col, egui::Stroke::NONE));
    }
    resp
}

pub(super) fn strip_button(
    pal: UiPalette,
    label: String,
    active: bool,
    accent: egui::Color32,
) -> egui::Button<'static> {
    if pal.is_oled {
        let fg = if active { accent } else { pal.text };
        let border = if active { accent } else { pal.item_border };
        egui::Button::new(
            egui::RichText::new(label)
                .size(11.5)
                .family(semibold_family())
                .color(fg),
        )
        .fill(egui::Color32::BLACK)
        .stroke(egui::Stroke::new(if active { 1.25 } else { 1.0 }, border))
        .corner_radius(egui::CornerRadius::same(6))
    } else {
        let fill = if active { accent } else { pal.btn_idle };
        egui::Button::new(
            egui::RichText::new(label)
                .size(11.5)
                .family(semibold_family())
                .color(contrast_on(fill)),
        )
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(6))
    }
}

#[cfg(feature = "plus")]
pub(super) fn services_dropdown_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    running_cnt: usize,
    total_cnt: usize,
    open: bool,
) -> egui::Response {
    let active = running_cnt > 0;
    let emerald = egui::Color32::from_rgb(16, 185, 129);
    let label = format!("Services ({running_cnt}/{total_cnt})");
    let font = egui::FontId::new(11.0, semibold_family());
    let g_measure = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), pal.text);
    let desired_w = (g_measure.size().x + 38.0).max(98.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, 22.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if open {
            blend_color(pal.card_bg, pal.accent, 0.16)
        } else if active {
            blend_color(pal.card_bg, emerald, 0.13)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };
        let border = if open {
            pal.accent
        } else if active {
            if pal.is_oled {
                emerald
            } else {
                blend_color(pal.item_border, emerald, 0.65)
            }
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
            egui::Stroke::new(if open || active || hovered { 1.15 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let dot_center = egui::pos2(rect.left() + 10.5, rect.center().y);
        if active {
            let halo = egui::Color32::from_rgba_unmultiplied(
                emerald.r(),
                emerald.g(),
                emerald.b(),
                if pal.is_light { 58 } else { 78 },
            );
            ui.painter()
                .circle_stroke(dot_center, 5.2, egui::Stroke::new(1.2, halo));
            ui.painter().circle_filled(dot_center, 3.2, emerald);
        } else {
            ui.painter()
                .circle_filled(dot_center, 2.9, pal.muted.linear_multiply(0.50));
        }

        let txt_col = if open {
            pal.accent
        } else if active || hovered {
            pal.text
        } else {
            pal.muted
        };
        let g = ui.painter().layout_no_wrap(label, font, txt_col);
        ui.painter().galley(
            egui::pos2(rect.left() + 20.0, rect.center().y - g.size().y * 0.5),
            g,
            txt_col,
        );

        let arrow_col = if active && !open {
            emerald
        } else if pal.is_light && contrast_on(pal.accent) != egui::Color32::WHITE {
            blend_color(egui::Color32::from_rgb(36, 32, 27), pal.accent, 0.70)
        } else {
            pal.accent
        };
        let cx = rect.right() - 10.5;
        let cy = rect.center().y;
        let pts = if open {
            vec![
                egui::pos2(cx, cy - 3.0),
                egui::pos2(cx - 4.0, cy + 2.8),
                egui::pos2(cx + 4.0, cy + 2.8),
            ]
        } else {
            vec![
                egui::pos2(cx - 4.0, cy - 2.2),
                egui::pos2(cx + 4.0, cy - 2.2),
                egui::pos2(cx, cy + 3.5),
            ]
        };
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, arrow_col, egui::Stroke::NONE));
    }
    resp
}

