//! MODULE: src/ui/kit/controls.rs
//! OWNS: Capsule switches, segmented controls, hero/strip buttons, vector MiniIcon buttons, and chips.
//! DEPENDS_ON: eframe::egui, ui::kit::theme::Palette
//! INVARIANTS: All icon buttons paint crisp DPI-independent vector geometry (zero emoji tofu).
//! TESTS: tests/ui_kit_tests.rs

use super::theme::{Palette, contrast_text_on};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};

/// DPI-independent vector glyphs rendered by `mini_icon_button`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniIcon {
    Up,
    Down,
    Plus,
    Trash,
    Copy,
    Edit,
    Close,
    Refresh,
    Folder,
    Hamburger,
    Gear,
    Play,
    Stop,
}

/// Parameters for rendering a Linked Model chip inside the Routing Set deck.
pub struct ChipSpec<'a> {
    pub label: &'a str,
    pub engine_color: Color32,
    pub is_first: bool,
    pub is_selected: bool,
    pub is_loaded: bool,
}

/// Tactile macOS/iOS-style capsule toggle switch.
pub fn capsule_switch(ui: &mut Ui, pal: &Palette, on: &mut bool) -> Response {
    let desired = Vec2::new(34.0, 18.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    let anim = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track_fill = if *on {
        pal.accent
    } else if resp.hovered() {
        pal.bg_hover
    } else {
        pal.bg_recessed
    };
    let track_stroke = if *on {
        Stroke::new(1.0, pal.accent)
    } else {
        Stroke::new(1.0, pal.border_strong)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        track_fill,
        track_stroke,
        StrokeKind::Inside,
    );

    let radius = 6.5;
    let x = egui::lerp((rect.left() + 9.0)..=(rect.right() - 9.0), anim);
    let thumb_col = if *on {
        pal.on_accent
    } else {
        pal.text_secondary
    };
    ui.painter()
        .circle_filled(Pos2::new(x, rect.center().y), radius, thumb_col);
    resp
}

/// Horizontal pill segmented selector; returns `true` when the active value changed.
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    pal: &Palette,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(pal.bg_recessed)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, label) in items {
                    let active = *current == val;
                    let fill = if active { pal.accent } else { Color32::TRANSPARENT };
                    let text_col = if active {
                        pal.on_accent
                    } else {
                        pal.text_secondary
                    };
                    let btn = egui::Button::new(RichText::new(label).size(11.5).color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(4))
                        .min_size(Vec2::new(0.0, 22.0));
                    if ui.add(btn).clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// High-emphasis primary or destructive action button (Launch / Unload / Stop All).
pub fn hero_button(
    ui: &mut Ui,
    label: &str,
    fill: Color32,
    min_width: f32,
) -> Response {
    let txt = contrast_text_on(fill);
    let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(txt))
        .fill(fill)
        .stroke(Stroke::new(1.0, fill.gamma_multiply(1.15)))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(min_width, 28.0));
    ui.add(btn)
}

/// Compact header-strip action button with subtle active highlight.
pub fn strip_button(ui: &mut Ui, pal: &Palette, label: &str, active: bool) -> Response {
    let fill = if active { pal.accent_soft } else { pal.bg_card };
    let border = if active { pal.accent } else { pal.border };
    let text = if active { pal.accent } else { pal.text_primary };
    let btn = egui::Button::new(RichText::new(label).size(11.5).color(text))
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(0.0, 24.0));
    ui.add(btn)
}

/// Crisp 22x22 native vector icon button with tooltip and optional danger tint.
pub fn mini_icon_button(
    ui: &mut Ui,
    pal: &Palette,
    icon: MiniIcon,
    tooltip: &str,
    danger: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let bg = if resp.hovered() {
        if danger {
            pal.danger.gamma_multiply(0.22)
        } else {
            pal.bg_hover
        }
    } else {
        pal.bg_card
    };
    let border = if resp.hovered() && danger {
        pal.danger
    } else if resp.hovered() {
        pal.border_strong
    } else {
        pal.border
    };
    let fg = if danger && resp.hovered() {
        pal.danger
    } else if resp.hovered() {
        pal.text_primary
    } else {
        pal.text_secondary
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    paint_mini_icon(ui, rect.center(), icon, fg);
    resp.on_hover_text(tooltip)
}

/// Compact linked-model chip inside a Routing Set card.
pub fn linked_model_chip(ui: &mut Ui, pal: &Palette, spec: &ChipSpec<'_>) -> Response {
    let prefix = if spec.is_first { "1st  " } else { "" };
    let fill = if spec.is_selected {
        pal.accent_soft
    } else if spec.is_loaded {
        pal.success.gamma_multiply(0.14)
    } else {
        pal.bg_recessed
    };
    let border = if spec.is_selected {
        pal.accent
    } else if spec.is_loaded {
        pal.success.gamma_multiply(0.65)
    } else {
        pal.border
    };
    let text = format!("{prefix}{}", spec.label);
    let btn = egui::Button::new(RichText::new(text).size(11.5).color(pal.text_primary))
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(12))
        .min_size(Vec2::new(0.0, 22.0));
    let resp = ui.add(btn);

    // Subtle left engine-family color dot
    let dot_pos = Pos2::new(resp.rect.left() + 5.0, resp.rect.center().y);
    ui.painter()
        .circle_filled(dot_pos, 2.5, spec.engine_color);
    resp
}

fn paint_mini_icon(ui: &Ui, c: Pos2, icon: MiniIcon, fg: Color32) {
    let p = ui.painter();
    let st = Stroke::new(1.5, fg);
    match icon {
        MiniIcon::Up => {
            p.line_segment([Pos2::new(c.x - 4.0, c.y + 2.0), Pos2::new(c.x, c.y - 3.0)], st);
            p.line_segment([Pos2::new(c.x, c.y - 3.0), Pos2::new(c.x + 4.0, c.y + 2.0)], st);
        }
        MiniIcon::Down => {
            p.line_segment([Pos2::new(c.x - 4.0, c.y - 2.0), Pos2::new(c.x, c.y + 3.0)], st);
            p.line_segment([Pos2::new(c.x, c.y + 3.0), Pos2::new(c.x + 4.0, c.y - 2.0)], st);
        }
        MiniIcon::Plus => {
            p.line_segment([Pos2::new(c.x - 4.5, c.y), Pos2::new(c.x + 4.5, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y - 4.5), Pos2::new(c.x, c.y + 4.5)], st);
        }
        MiniIcon::Close => {
            p.line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], st);
            p.line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], st);
        }
        MiniIcon::Trash => {
            p.line_segment([Pos2::new(c.x - 4.5, c.y - 3.0), Pos2::new(c.x + 4.5, c.y - 3.0)], st);
            let box_r = Rect::from_min_max(
                Pos2::new(c.x - 3.5, c.y - 3.0),
                Pos2::new(c.x + 3.5, c.y + 4.5),
            );
            p.rect_stroke(box_r, CornerRadius::same(1), st, StrokeKind::Inside);
        }
        MiniIcon::Copy => {
            let r1 = Rect::from_min_max(Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 2.0, c.y + 2.0));
            let r2 = Rect::from_min_max(Pos2::new(c.x - 1.0, c.y - 1.0), Pos2::new(c.x + 4.5, c.y + 4.5));
            p.rect_stroke(r1, CornerRadius::same(1), st, StrokeKind::Inside);
            p.rect_stroke(r2, CornerRadius::same(1), st, StrokeKind::Inside);
        }
        MiniIcon::Edit => {
            p.line_segment([Pos2::new(c.x - 4.0, c.y + 4.0), Pos2::new(c.x + 3.5, c.y - 3.5)], st);
            p.line_segment([Pos2::new(c.x - 4.0, c.y + 4.0), Pos2::new(c.x - 1.5, c.y + 4.0)], st);
        }
        MiniIcon::Refresh => {
            p.circle_stroke(c, 4.2, st);
            p.line_segment([Pos2::new(c.x + 2.5, c.y - 5.0), Pos2::new(c.x + 5.0, c.y - 1.5)], st);
        }
        MiniIcon::Folder => {
            let r = Rect::from_min_max(Pos2::new(c.x - 5.0, c.y - 2.5), Pos2::new(c.x + 5.0, c.y + 4.0));
            p.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Inside);
            p.line_segment([Pos2::new(c.x - 4.5, c.y - 4.0), Pos2::new(c.x - 0.5, c.y - 4.0)], st);
        }
        MiniIcon::Hamburger => {
            for dy in [-3.5, 0.0, 3.5] {
                p.line_segment([Pos2::new(c.x - 5.0, c.y + dy), Pos2::new(c.x + 5.0, c.y + dy)], st);
            }
        }
        MiniIcon::Gear => {
            p.circle_stroke(c, 3.6, st);
            p.circle_filled(c, 1.4, fg);
        }
        MiniIcon::Play => {
            let pts = vec![
                Pos2::new(c.x - 3.0, c.y - 4.5),
                Pos2::new(c.x + 4.5, c.y),
                Pos2::new(c.x - 3.0, c.y + 4.5),
            ];
            p.add(Shape::convex_polygon(pts, fg, Stroke::NONE));
        }
        MiniIcon::Stop => {
            let r = Rect::from_center_size(c, Vec2::splat(7.5));
            p.rect_filled(r, CornerRadius::same(1), fg);
        }
    }
}