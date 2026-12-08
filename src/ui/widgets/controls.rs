use crate::ui::fonts::semibold_family;
use crate::ui::theme::{blend_color, contrast_on, UiPalette};
use eframe::egui;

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
            crate::ui::theme::blend_color(pal.btn_idle, active_col, 0.16 * hov_t)
        } else {
            pal.btn_idle
        };
        let border = if hovered { active_col } else { pal.item_border };
        let fg = if hovered {
            active_col
        } else if danger {
            crate::ui::theme::blend_color(pal.muted, active_col, 0.55)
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
    let name_font = egui::FontId::new(11.0, crate::ui::fonts::semibold_family());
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
            crate::ui::theme::blend_color(pal.accent, egui::Color32::WHITE, 0.06 * hov_t)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };

        let border = if active {
            pal.accent
        } else if hovered {
            crate::ui::theme::blend_color(pal.item_border, pal.accent, 0.65)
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
    let title_font = egui::FontId::new(11.3, crate::ui::fonts::semibold_family());
    let sub_font = egui::FontId::new(9.8, egui::FontFamily::Proportional);
    let badge_font = egui::FontId::new(8.8, crate::ui::fonts::semibold_family());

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
                crate::ui::theme::contrast_on(init_col)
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
                crate::ui::theme::blend_color(pal.text, spec.engine_color, 0.55)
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
