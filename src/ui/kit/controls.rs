//! MODULE: src/ui/kit/controls.rs
//! OWNS: Exact v1.9.0 animated capsule switches, segmented toggles, hero pills, routing pills & model chips.
//! DEPENDS_ON: eframe::egui, ui::kit::{fonts, theme}
//! INVARIANTS: Zero raw ASCII icons; OLED stays pure #000000 with colored outlines; 0% idle CPU.
//! TESTS: tests/ui_kit_tests.rs

use super::fonts::semibold_family;
use super::theme::{Palette, blend_color, contrast_text_on};
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Pos2, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniIcon {
    Up, Down, Left, Right, Plus, Trash, Copy, Edit, Close, Refresh, Folder, Hamburger, Play,
}

pub struct ChipSpec<'a> {
    pub label: &'a str,
    pub engine_label: &'a str,
    pub engine_color: Color32,
    pub is_default: bool,
    pub is_first: bool,
    pub is_selected: bool,
    pub is_loaded: bool,
    pub rpc_badge: &'a str,
    pub rpc_online: bool,
    pub has_pair: bool,
}

pub fn paint_capsule_switch(ui: &Ui, rect: Rect, id: egui::Id, pal: &Palette, on: bool, active_col: Color32, hovered: bool) {
    let t = ui.ctx().animate_bool_with_time(id, on, 0.09);
    let r = (rect.height() * 0.5).round() as u8;
    let track_fill = if pal.is_oled {
        if t > 0.05 { Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), (t * 48.0) as u8) } else { Color32::BLACK }
    } else {
        let off = if pal.is_light { Color32::from_rgb(206, 197, 182) } else { Color32::from_rgb(48, 53, 66) };
        blend_color(off, active_col, t)
    };
    let track_stroke = if pal.is_oled {
        if on { active_col } else if hovered { pal.text_muted } else { pal.item_border }
    } else if hovered { active_col } else { blend_color(pal.item_border, active_col, t * 0.5) };
    ui.painter().rect_filled(rect, CornerRadius::same(r), track_fill);
    ui.painter().rect_stroke(rect, CornerRadius::same(r), Stroke::new(if pal.is_oled && on { 1.25 } else { 1.0 }, track_stroke), StrokeKind::Inside);

    let pad = 2.5;
    let thumb_r = (rect.height() * 0.5 - pad).max(4.0);
    let cx = egui::lerp((rect.left() + pad + thumb_r)..=(rect.right() - pad - thumb_r), t);
    let thumb_col = if pal.is_oled { if on { active_col } else { pal.text_muted } } else { Color32::WHITE };
    if !pal.is_oled {
        ui.painter().circle_filled(Pos2::new(cx, rect.center().y + 0.8), thumb_r, Color32::from_black_alpha(38));
    }
    ui.painter().circle_filled(Pos2::new(cx, rect.center().y), thumb_r, thumb_col);
}

pub fn capsule_switch(ui: &mut Ui, pal: &Palette, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(30.0, 16.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    if ui.is_rect_visible(rect) {
        paint_capsule_switch(ui, rect, resp.id, pal, *on, pal.accent, resp.hovered());
    }
    resp
}

pub fn capsule_toggle_labeled(ui: &mut Ui, pal: &Palette, value: &mut bool, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(10.8), if *value { pal.text_primary } else { pal.text_muted });
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 36.0, 18.0), Sense::click());
    if resp.clicked() { *value = !*value; resp.mark_changed(); }
    if ui.is_rect_visible(rect) {
        let lbl_col = if *value || resp.hovered() { pal.text_primary } else { pal.text_muted };
        let g2 = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(10.8), lbl_col);
        ui.painter().galley(Pos2::new(rect.left(), rect.center().y - g2.size().y * 0.5), g2, lbl_col);
        let cap_rect = Rect::from_center_size(Pos2::new(rect.right() - 15.0, rect.center().y), Vec2::new(30.0, 16.0));
        paint_capsule_switch(ui, cap_rect, resp.id, pal, *value, pal.accent, resp.hovered());
    }
    resp
}

pub fn segmented_control<T: Copy + PartialEq>(ui: &mut Ui, pal: &Palette, current: &mut T, items: &[(T, &str)]) -> bool {
    let mut changed = false;
    Frame::NONE.fill(pal.bg_recessed).stroke(Stroke::new(1.0, pal.item_border)).corner_radius(CornerRadius::same(7)).inner_margin(Margin::same(2)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for &(val, label) in items {
                let active = *current == val;
                let fill = if pal.is_oled { Color32::BLACK } else if active { pal.accent } else { Color32::TRANSPARENT };
                let txt = if pal.is_oled { if active { pal.accent } else { pal.text_muted } } else if active { contrast_text_on(pal.accent) } else { pal.text_muted };
                let stroke = if pal.is_oled && active { Stroke::new(1.2, pal.accent) } else { Stroke::NONE };
                let btn = egui::Button::new(RichText::new(label).size(10.5).family(semibold_family()).color(txt))
                    .fill(fill).stroke(stroke).corner_radius(CornerRadius::same(5));
                if ui.add(btn).clicked() && !active { *current = val; changed = true; }
            }
        });
    });
    changed
}

pub fn hero_button(ui: &mut Ui, label: &str, accent: Color32, min_width: f32) -> Response {
    let is_oled = ui.visuals().panel_fill == Color32::BLACK;
    let font = FontId::new(11.2, semibold_family());
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new((g.size().x + 24.0).max(min_width), 25.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hov_t = ui.ctx().animate_bool_with_time(resp.id.with("hero"), resp.hovered(), 0.08);
        let fill = if is_oled {
            if hov_t > 0.02 { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (hov_t * 36.0) as u8) } else { Color32::BLACK }
        } else { blend_color(accent, Color32::WHITE, 0.08 * hov_t) };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
        if is_oled {
            ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.35 + 0.25 * hov_t, accent), StrokeKind::Inside);
        } else {
            let y = rect.top() + 1.0;
            ui.painter().line_segment([Pos2::new(rect.left() + 7.0, y), Pos2::new(rect.right() - 7.0, y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 75)));
        }
        let fg = if is_oled { accent } else { contrast_text_on(accent) };
        let g2 = ui.painter().layout_no_wrap(label.to_string(), font, fg);
        ui.painter().galley(Pos2::new(rect.center().x - g2.size().x * 0.5, rect.center().y - g2.size().y * 0.5), g2, fg);
    }
    resp
}

pub fn strip_button_colored(ui: &mut Ui, pal: &Palette, label: &str, active: bool, accent: Color32) -> Response {
    let btn = if pal.is_oled {
        egui::Button::new(RichText::new(label).size(11.5).family(semibold_family()).color(if active { accent } else { pal.text_primary }))
            .fill(Color32::BLACK)
            .stroke(Stroke::new(if active { 1.25 } else { 1.0 }, if active { accent } else { pal.item_border }))
            .corner_radius(CornerRadius::same(6))
    } else {
        let fill = if active { accent } else { pal.btn_idle };
        egui::Button::new(RichText::new(label).size(11.5).family(semibold_family()).color(contrast_text_on(fill)))
            .fill(fill).corner_radius(CornerRadius::same(6))
    };
    ui.add(btn)
}

pub fn strip_button(ui: &mut Ui, pal: &Palette, label: &str, active: bool) -> Response {
    strip_button_colored(ui, pal, label, active, pal.accent)
}

pub fn routing_set_pill(ui: &mut Ui, pal: &Palette, name: &str, count: usize, active: bool, hover_text: &str) -> Response {
    let nf = FontId::new(11.0, semibold_family());
    let cf = FontId::new(9.5, FontFamily::Monospace);
    let gn = ui.painter().layout_no_wrap(name.to_string(), nf.clone(), pal.text_primary);
    let gc = ui.painter().layout_no_wrap(count.to_string(), cf.clone(), pal.text_primary);
    let cnt_w = (gc.size().x + 8.0).max(16.0);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(gn.size().x + cnt_w + 26.0, 24.0), Sense::click());
    if !hover_text.is_empty() { resp = resp.on_hover_text(hover_text); }
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui.ctx().animate_bool_with_time(resp.id.with("rset"), hovered, 0.08);
        let fill = if pal.is_oled {
            if hovered && !active { Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), (hov_t * 24.0) as u8) } else { Color32::BLACK }
        } else if active { blend_color(pal.accent, Color32::WHITE, 0.06 * hov_t) } else if hovered { pal.bg_hover } else { pal.btn_idle };
        let border = if active { pal.accent } else if hovered { blend_color(pal.item_border, pal.accent, 0.65) } else { pal.item_border };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        if pal.is_oled || !active {
            ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(if active { 1.35 } else { 1.0 }, border), StrokeKind::Inside);
        }
        let fg = if active { if pal.is_oled { pal.accent } else { pal.on_accent } } else if hovered || pal.is_oled { pal.text_primary } else { pal.btn_idle_text };
        let gn2 = ui.painter().layout_no_wrap(name.to_string(), nf, fg);
        ui.painter().galley(Pos2::new(rect.left() + 9.0, rect.center().y - gn2.size().y * 0.5), gn2, fg);
        let cr = Rect::from_min_size(Pos2::new(rect.right() - cnt_w - 5.0, rect.center().y - 7.5), Vec2::new(cnt_w, 15.0));
        let cbg = if pal.is_oled { Color32::BLACK } else if active { Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 36) } else { pal.bg_recessed };
        ui.painter().rect_filled(cr, CornerRadius::same(7), cbg);
        if pal.is_oled {
            ui.painter().rect_stroke(cr, CornerRadius::same(7), Stroke::new(1.0, if active { pal.accent } else { pal.item_border }), StrokeKind::Inside);
        }
        let cfg = if active { fg } else { pal.text_muted };
        let gc2 = ui.painter().layout_no_wrap(count.to_string(), cf, cfg);
        ui.painter().galley(Pos2::new(cr.center().x - gc2.size().x * 0.5, cr.center().y - gc2.size().y * 0.5), gc2, cfg);
    }
    resp
}

pub fn mini_icon_button(ui: &mut Ui, pal: &Palette, icon: MiniIcon, tooltip: &str, danger: bool) -> Response {
    let sz = if icon == MiniIcon::Hamburger { Vec2::new(26.0, 22.0) } else { Vec2::new(19.0, 19.0) };
    let (rect, mut resp) = ui.allocate_exact_size(sz, Sense::click());
    if !tooltip.is_empty() { resp = resp.on_hover_text(tooltip); }
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let active_col = if danger { Color32::from_rgb(239, 68, 68) } else { pal.accent };
        let fill = if pal.is_oled { Color32::BLACK } else if hovered { blend_color(pal.btn_idle, active_col, 0.16) } else { pal.btn_idle };
        let border = if hovered { active_col } else { pal.item_border };
        let fg = if hovered { active_col } else if danger { blend_color(pal.text_muted, active_col, 0.55) } else { pal.text_primary };
        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(if hovered { 1.15 } else { 1.0 }, border), StrokeKind::Inside);
        let (c, st, p) = (rect.center(), Stroke::new(1.5, fg), ui.painter());
        match icon {
            MiniIcon::Hamburger => { for dy in [-4.0, 0.0, 4.0] { p.line_segment([Pos2::new(c.x - 5.5, c.y + dy), Pos2::new(c.x + 5.5, c.y + dy)], st); } }
            MiniIcon::Left => { p.line_segment([Pos2::new(c.x + 1.8, c.y - 3.6), Pos2::new(c.x - 2.0, c.y)], st); p.line_segment([Pos2::new(c.x - 2.0, c.y), Pos2::new(c.x + 1.8, c.y + 3.6)], st); }
            MiniIcon::Right => { p.line_segment([Pos2::new(c.x - 1.8, c.y - 3.6), Pos2::new(c.x + 2.0, c.y)], st); p.line_segment([Pos2::new(c.x + 2.0, c.y), Pos2::new(c.x - 1.8, c.y + 3.6)], st); }
            MiniIcon::Up => { p.line_segment([Pos2::new(c.x - 3.6, c.y + 1.6), Pos2::new(c.x, c.y - 2.0)], st); p.line_segment([Pos2::new(c.x, c.y - 2.0), Pos2::new(c.x + 3.6, c.y + 1.6)], st); }
            MiniIcon::Down => { p.line_segment([Pos2::new(c.x - 3.6, c.y - 1.6), Pos2::new(c.x, c.y + 2.0)], st); p.line_segment([Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x + 3.6, c.y - 1.6)], st); }
            MiniIcon::Close | MiniIcon::Trash => { p.line_segment([Pos2::new(c.x - 3.1, c.y - 3.1), Pos2::new(c.x + 3.1, c.y + 3.1)], st); p.line_segment([Pos2::new(c.x + 3.1, c.y - 3.1), Pos2::new(c.x - 3.1, c.y + 3.1)], st); }
            MiniIcon::Plus => { p.line_segment([Pos2::new(c.x - 3.8, c.y), Pos2::new(c.x + 3.8, c.y)], st); p.line_segment([Pos2::new(c.x, c.y - 3.8), Pos2::new(c.x, c.y + 3.8)], st); }
            MiniIcon::Copy => {
                p.rect_stroke(Rect::from_center_size(c + Vec2::new(1.5, 1.5), Vec2::splat(6.5)), CornerRadius::same(1), Stroke::new(1.2, fg), StrokeKind::Inside);
                p.rect_stroke(Rect::from_center_size(c - Vec2::new(1.5, 1.5), Vec2::splat(6.5)), CornerRadius::same(1), Stroke::new(1.2, fg), StrokeKind::Inside);
            }
            MiniIcon::Edit => { p.line_segment([Pos2::new(c.x - 3.5, c.y + 3.5), Pos2::new(c.x + 3.5, c.y - 3.5)], Stroke::new(1.7, fg)); }
            MiniIcon::Refresh => { p.circle_stroke(c, 3.8, Stroke::new(1.3, fg)); }
            MiniIcon::Folder => { p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(8.5, 6.0)), CornerRadius::same(1), Stroke::new(1.2, fg), StrokeKind::Inside); }
            MiniIcon::Play => { p.add(egui::Shape::convex_polygon(vec![Pos2::new(c.x - 2.6, c.y - 3.6), Pos2::new(c.x + 3.6, c.y), Pos2::new(c.x - 2.6, c.y + 3.6)], fg, Stroke::NONE)); }
        }
    }
    resp
}

pub fn linked_model_chip(ui: &mut Ui, pal: &Palette, spec: &ChipSpec<'_>) -> Response {
    let tf = FontId::new(11.3, semibold_family());
    let sf = FontId::new(9.8, FontFamily::Proportional);
    let bf = FontId::new(8.8, semibold_family());
    let gt = ui.painter().layout_no_wrap(spec.label.to_string(), tf, pal.text_primary);
    let ge = ui.painter().layout_no_wrap(spec.engine_label.to_string(), sf.clone(), spec.engine_color);
    let row1_w = if spec.is_default { 10.0 } else { 0.0 } + gt.size().x + if spec.is_first { 32.0 } else { 0.0 };
    let gp = spec.has_pair.then(|| ui.painter().layout_no_wrap("Paired".to_string(), bf.clone(), pal.text_primary));
    let gr = (!spec.rpc_badge.is_empty()).then(|| ui.painter().layout_no_wrap(spec.rpc_badge.to_string(), bf.clone(), pal.text_primary));
    let pair_w = gp.as_ref().map(|g| g.size().x + 10.0).unwrap_or(0.0);
    let rpc_w = gr.as_ref().map(|g| g.size().x + 10.0).unwrap_or(0.0);
    let mut badges_w = 0.0;
    if pair_w > 0.0 { badges_w += 6.0 + pair_w; }
    if rpc_w > 0.0 { badges_w += if pair_w > 0.0 { 4.0 } else { 6.0 } + rpc_w; }
    let row2_w = 10.0 + ge.size().x + badges_w;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row1_w.max(row2_w) + 18.0, 38.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let hov_t = ui.ctx().animate_bool_with_time(resp.id.with("lchip"), hovered, 0.08);
        let init_col = if pal.edit_mode { pal.edit_hl } else { pal.accent };
        let fill = if pal.is_oled {
            if hovered { Color32::from_rgba_unmultiplied(spec.engine_color.r(), spec.engine_color.g(), spec.engine_color.b(), (hov_t * 20.0) as u8) } else { Color32::BLACK }
        } else if spec.is_selected { pal.item_sel_bg } else if hovered { pal.bg_hover } else { pal.bg_recessed };
        let stroke = if spec.is_first { Stroke::new(1.75, init_col) }
            else if spec.is_selected { Stroke::new(1.35, pal.item_sel_border) }
            else if hovered { Stroke::new(1.15, spec.engine_color) }
            else { Stroke::new(1.0, Color32::from_rgba_unmultiplied(spec.engine_color.r(), spec.engine_color.g(), spec.engine_color.b(), if pal.is_oled { 145 } else { 115 })) };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(8), stroke, StrokeKind::Inside);

        let (mut x1, y1) = (rect.left() + 9.0, rect.top() + 12.0);
        if spec.is_default {
            ui.painter().circle_filled(Pos2::new(x1 + 2.5, y1), 2.5, if spec.is_first { init_col } else { pal.text_muted });
            x1 += 9.5;
        }
        ui.painter().galley(Pos2::new(x1, y1 - gt.size().y * 0.5), gt, pal.text_primary);
        if spec.is_first {
            let br = Rect::from_min_size(Pos2::new(rect.right() - 32.0, y1 - 7.0), Vec2::new(24.0, 14.0));
            ui.painter().rect_filled(br, CornerRadius::same(7), if pal.is_oled { Color32::BLACK } else { init_col });
            if pal.is_oled { ui.painter().rect_stroke(br, CornerRadius::same(7), Stroke::new(1.0, init_col), StrokeKind::Inside); }
            let bfg = if pal.is_oled { init_col } else { contrast_text_on(init_col) };
            let g1 = ui.painter().layout_no_wrap("1st".to_string(), bf.clone(), bfg);
            ui.painter().galley(Pos2::new(br.center().x - g1.size().x * 0.5, br.center().y - g1.size().y * 0.5), g1, bfg);
        }

        let (y2, dot_col) = (rect.bottom() - 10.5, if spec.is_loaded { pal.success } else { spec.engine_color });
        let dot_c = Pos2::new(rect.left() + 11.5, y2);
        ui.painter().circle_filled(dot_c, 4.5, Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 42));
        ui.painter().circle_filled(dot_c, 2.5, dot_col);
        let eng_fg = if pal.is_light { blend_color(pal.text_primary, spec.engine_color, 0.55) } else { spec.engine_color };
        let ge2 = ui.painter().layout_no_wrap(spec.engine_label.to_string(), sf, eng_fg);
        let eng_right = rect.left() + 19.0 + ge2.size().x;
        ui.painter().galley(Pos2::new(rect.left() + 19.0, y2 - ge2.size().y * 0.5), ge2, eng_fg);

        let mut bx = eng_right + 6.0;
        if let Some(g_p) = gp {
            let pcol = Color32::from_rgb(34, 211, 238);
            let pw = g_p.size().x + 10.0;
            let pr = Rect::from_min_size(Pos2::new(bx, y2 - 6.5), Vec2::new(pw, 13.0));
            ui.painter().rect_filled(pr, CornerRadius::same(6), if pal.is_oled { Color32::BLACK } else { Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 26) });
            ui.painter().rect_stroke(pr, CornerRadius::same(6), Stroke::new(0.9, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 145)), StrokeKind::Inside);
            let gp2 = ui.painter().layout_no_wrap("Paired".to_string(), bf.clone(), pcol);
            ui.painter().galley(Pos2::new(pr.center().x - gp2.size().x * 0.5, pr.center().y - gp2.size().y * 0.5), gp2, pcol);
            bx += pw + 4.0;
        }
        if let Some(g_r) = gr {
            let rcol = if spec.rpc_online { pal.success } else if spec.rpc_badge == "Local" { pal.warning } else { pal.text_muted };
            let rw = g_r.size().x + 10.0;
            let pr = Rect::from_min_size(Pos2::new(bx, y2 - 6.5), Vec2::new(rw, 13.0));
            ui.painter().rect_filled(pr, CornerRadius::same(6), if pal.is_oled { Color32::BLACK } else { Color32::from_rgba_unmultiplied(rcol.r(), rcol.g(), rcol.b(), 26) });
            ui.painter().rect_stroke(pr, CornerRadius::same(6), Stroke::new(0.9, Color32::from_rgba_unmultiplied(rcol.r(), rcol.g(), rcol.b(), 145)), StrokeKind::Inside);
            let gr2 = ui.painter().layout_no_wrap(spec.rpc_badge.to_string(), bf, rcol);
            ui.painter().galley(Pos2::new(pr.center().x - gr2.size().x * 0.5, pr.center().y - gr2.size().y * 0.5), gr2, rcol);
        }
    }
    resp
}