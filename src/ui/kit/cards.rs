//! MODULE: src/ui/kit/cards.rs
//! OWNS: Elevated/recessed card frames, status pills, badges, disclosure headers & accordion headers.
//! DEPENDS_ON: eframe::egui, ui::kit::theme::Palette
//! INVARIANTS: Uses `ui.make_persistent_id` (zero deprecated `Id::new`) and crisp vector chevrons.
//! TESTS: tests/ui_kit_tests.rs

use super::theme::Palette;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Pos2, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, collapsing_header::CollapsingState,
};

/// Elevated container card for primary inspector/setup sections.
pub fn elevated_card_frame(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
}

/// Recessed container card for code previews, nested groups, and secondary wells.
pub fn recessed_card_frame(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.bg_recessed)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
}

/// Compact header strip card used inside the two-strip top bar.
pub fn strip_card_frame(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 4))
}

/// Compact semantic pill badge (`[VRAM]`, engine family tag, version tag, etc.).
pub fn pill_badge(ui: &mut Ui, _pal: &Palette, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(color));
        });
}

/// Status pill with a crisp vector indicator dot (running vs. standby).
pub fn status_dot_pill(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    active: bool,
    active_color: Color32,
) {
    let dot_col = if active { active_color } else { pal.text_muted };
    let border = if active {
        active_color.gamma_multiply(0.55)
    } else {
        pal.border
    };
    let fill = if active {
        active_color.gamma_multiply(0.14)
    } else {
        pal.bg_recessed
    };

    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.2, dot_col);
                let txt_col = if active {
                    pal.text_primary
                } else {
                    pal.text_secondary
                };
                ui.label(RichText::new(label).size(11.0).color(txt_col));
            });
        });
}

/// Collapsible inspector section with a tactile full-row header, vector chevron, and optional badge.
pub fn section_disclosure(
    ui: &mut Ui,
    pal: &Palette,
    id_salt: &str,
    title: &str,
    badge_text: Option<&str>,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let is_open = state.is_open();

    let desired = Vec2::new(ui.available_width(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        state.toggle(ui);
    }

    let bg = if resp.hovered() {
        pal.bg_hover
    } else {
        pal.bg_recessed
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        bg,
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    paint_chevron(
        ui,
        Pos2::new(rect.left() + 12.0, rect.center().y),
        is_open,
        pal.text_secondary,
    );

    let title_pos = Pos2::new(rect.left() + 24.0, rect.center().y);
    ui.painter().text(
        title_pos,
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        pal.text_primary,
    );

    if let Some(badge) = badge_text
        && !badge.is_empty()
    {
        ui.painter().text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            badge,
            egui::FontId::proportional(10.5),
            pal.accent,
        );
    }

    state.show_body_unindented(ui, |ui| {
        ui.add_space(4.0);
        elevated_card_frame(pal).show(ui, add_body);
        ui.add_space(4.0);
    });
    state.store(ui.ctx());
}

/// Clickable Model Group accordion header row for the sidebar.
pub fn accordion_header(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    subtitle: &str,
    count: usize,
    expanded: bool,
) -> Response {
    let desired = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if resp.hovered() {
        pal.bg_hover
    } else if expanded {
        pal.bg_card
    } else {
        pal.bg_recessed
    };
    let border = if expanded {
        pal.border_strong
    } else {
        pal.border
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    paint_chevron(
        ui,
        Pos2::new(rect.left() + 11.0, rect.center().y),
        expanded,
        if expanded { pal.accent } else { pal.text_muted },
    );

    let title_y = if subtitle.trim().is_empty() {
        rect.center().y
    } else {
        rect.top() + 11.0
    };
    ui.painter().text(
        Pos2::new(rect.left() + 23.0, title_y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        pal.text_primary,
    );
    if !subtitle.trim().is_empty() {
        ui.painter().text(
            Pos2::new(rect.left() + 23.0, rect.bottom() - 9.0),
            egui::Align2::LEFT_CENTER,
            subtitle,
            egui::FontId::proportional(10.5),
            pal.text_muted,
        );
    }
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("{count}"),
        egui::FontId::proportional(10.5),
        pal.text_muted,
    );
    resp
}

fn paint_chevron(ui: &Ui, center: Pos2, down: bool, color: Color32) {
    let pts = if down {
        vec![
            Pos2::new(center.x - 4.0, center.y - 2.0),
            Pos2::new(center.x + 4.0, center.y - 2.0),
            Pos2::new(center.x, center.y + 3.0),
        ]
    } else {
        vec![
            Pos2::new(center.x - 2.0, center.y - 4.0),
            Pos2::new(center.x + 3.0, center.y),
            Pos2::new(center.x - 2.0, center.y + 4.0),
        ]
    };
    ui.painter().add(Shape::convex_polygon(pts, color, Stroke::NONE));
}