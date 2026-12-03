#![allow(dead_code)]

use super::drawer::RightDrawerTab;
use super::fonts::semibold_family;
use super::theme::{blend_color, UiPalette};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum AppView {
    Launch,
    Inspector,
    Paths,
    Engines,
    LanNodes,
    Appearance,
}

impl AppView {
    pub(crate) const PRIMARY: &'static [AppView] = &[AppView::Launch, AppView::Inspector];

    pub(crate) const SETUP: &'static [AppView] = &[
        AppView::Paths,
        AppView::Engines,
        AppView::LanNodes,
        AppView::Appearance,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            AppView::Launch => "Launch & Routing",
            AppView::Inspector => "Profile Inspector",
            AppView::Paths => "Paths & Folders",
            AppView::Engines => "Engines & Schemas",
            AppView::LanNodes => "LAN & Nodes",
            AppView::Appearance => "Appearance",
        }
    }

    pub(crate) fn tooltip(self) -> &'static str {
        match self {
            AppView::Launch => "Routing Sets, Load/Unload controls & Model Groups accordion",
            AppView::Inspector => "Separated model flag settings with Save, Export & Import",
            AppView::Paths => "Global paths, folders, Frontend, Ports & Companion Services",
            AppView::Engines => "Engine Families, Versions, Probe Flags & engine_schemas.toml",
            AppView::LanNodes => "Secondary Node & LAN RPC / Peer orchestration",
            AppView::Appearance => "Surface theme (True OLED / Dark / Light), accent & hints",
        }
    }

    pub(crate) fn is_setup_page(self) -> bool {
        matches!(
            self,
            AppView::Paths | AppView::Engines | AppView::LanNodes | AppView::Appearance
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavIcon {
    Hamburger,
    Launch,
    Inspector,
    Paths,
    Engines,
    LanNodes,
    Appearance,
    Edit,
    Hints,
    Code,
    Help,
    ErrorLog,
}

pub(crate) struct NavRailInput {
    pub active_view: AppView,
    pub expanded: bool,
    pub edit_mode: bool,
    pub show_plain_hints: bool,
    pub right_drawer: Option<RightDrawerTab>,
    pub show_error_log: bool,
    pub err_count: usize,
    pub has_unsaved: bool,
}

#[derive(Default)]
pub(crate) struct NavRailAction {
    pub select_view: Option<AppView>,
    pub toggle_expanded: bool,
    pub toggle_edit_mode: bool,
    pub toggle_hints: bool,
    pub toggle_code_drawer: bool,
    pub toggle_help_drawer: bool,
    pub toggle_error_log: bool,
}

fn paint_nav_icon(painter: &egui::Painter, rect: egui::Rect, icon: NavIcon, color: egui::Color32) {
    let c = rect.center();
    let s = (rect.width().min(rect.height()) * 0.44).max(5.0);
    let st = egui::Stroke::new(1.5, color);

    match icon {
        NavIcon::Hamburger => {
            for dy in [-s * 0.65, 0.0, s * 0.65] {
                painter.line_segment(
                    [egui::pos2(c.x - s, c.y + dy), egui::pos2(c.x + s, c.y + dy)],
                    st,
                );
            }
        }
        NavIcon::Launch => {
            let p1 = egui::pos2(c.x - s * 0.65, c.y - s * 0.85);
            let p2 = egui::pos2(c.x + s * 0.90, c.y);
            let p3 = egui::pos2(c.x - s * 0.65, c.y + s * 0.85);
            painter.line_segment([p1, p2], st);
            painter.line_segment([p2, p3], st);
            painter.line_segment([p3, p1], st);
        }
        NavIcon::Inspector => {
            let rows = [(-s * 0.65, -0.35), (0.0, 0.40), (s * 0.65, -0.15)];
            for (dy, kx) in rows {
                painter.line_segment(
                    [egui::pos2(c.x - s, c.y + dy), egui::pos2(c.x + s, c.y + dy)],
                    egui::Stroke::new(1.25, color),
                );
                painter.circle_filled(egui::pos2(c.x + s * kx, c.y + dy), 2.2, color);
            }
        }
        NavIcon::Paths => {
            let body = egui::Rect::from_min_max(
                egui::pos2(c.x - s, c.y - s * 0.45),
                egui::pos2(c.x + s, c.y + s * 0.80),
            );
            painter.rect_stroke(body, egui::CornerRadius::same(2), st, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    egui::pos2(c.x - s, c.y - s * 0.45),
                    egui::pos2(c.x - s * 0.75, c.y - s * 0.85),
                ],
                st,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.75, c.y - s * 0.85),
                    egui::pos2(c.x - s * 0.05, c.y - s * 0.85),
                ],
                st,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.05, c.y - s * 0.85),
                    egui::pos2(c.x + s * 0.20, c.y - s * 0.45),
                ],
                st,
            );
        }
        NavIcon::Engines => {
            let core = egui::Rect::from_center_size(c, egui::vec2(s * 1.25, s * 1.25));
            painter.rect_stroke(core, egui::CornerRadius::same(2), st, egui::StrokeKind::Inside);
            for d in [-s * 0.30, s * 0.30] {
                painter.line_segment(
                    [egui::pos2(c.x + d, core.top()), egui::pos2(c.x + d, core.top() - 2.6)],
                    st,
                );
                painter.line_segment(
                    [egui::pos2(c.x + d, core.bottom()), egui::pos2(c.x + d, core.bottom() + 2.6)],
                    st,
                );
                painter.line_segment(
                    [egui::pos2(core.left(), c.y + d), egui::pos2(core.left() - 2.6, c.y + d)],
                    st,
                );
                painter.line_segment(
                    [egui::pos2(core.right(), c.y + d), egui::pos2(core.right() + 2.6, c.y + d)],
                    st,
                );
            }
        }
        NavIcon::LanNodes => {
            let n1 = egui::pos2(c.x - s * 0.65, c.y - s * 0.55);
            let n2 = egui::pos2(c.x + s * 0.65, c.y + s * 0.55);
            let n3 = egui::pos2(c.x + s * 0.65, c.y - s * 0.55);
            painter.line_segment([n1, n3], egui::Stroke::new(1.2, color));
            painter.line_segment([n1, n2], egui::Stroke::new(1.2, color));
            painter.circle_filled(n1, 2.4, color);
            painter.circle_stroke(n2, 2.4, st);
            painter.circle_stroke(n3, 2.4, st);
        }
        NavIcon::Appearance => {
            painter.circle_stroke(c, s * 0.85, st);
            painter.circle_filled(egui::pos2(c.x + s * 0.25, c.y), s * 0.38, color);
        }
        NavIcon::Edit => {
            let p1 = egui::pos2(c.x - s * 0.75, c.y + s * 0.75);
            let p2 = egui::pos2(c.x + s * 0.65, c.y - s * 0.65);
            painter.line_segment([p1, p2], egui::Stroke::new(2.0, color));
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.85, c.y + s * 0.85),
                    egui::pos2(c.x + s * 0.85, c.y + s * 0.85),
                ],
                egui::Stroke::new(1.2, color),
            );
        }
        NavIcon::Hints => {
            painter.circle_stroke(egui::pos2(c.x, c.y - s * 0.20), s * 0.58, st);
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.32, c.y + s * 0.65),
                    egui::pos2(c.x + s * 0.32, c.y + s * 0.65),
                ],
                st,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - s * 0.20, c.y + s * 0.92),
                    egui::pos2(c.x + s * 0.20, c.y + s * 0.92),
                ],
                st,
            );
        }
        NavIcon::Code => {
            painter.line_segment(
                [egui::pos2(c.x - s * 0.45, c.y - s * 0.55), egui::pos2(c.x - s * 0.95, c.y)],
                st,
            );
            painter.line_segment(
                [egui::pos2(c.x - s * 0.95, c.y), egui::pos2(c.x - s * 0.45, c.y + s * 0.55)],
                st,
            );
            painter.line_segment(
                [egui::pos2(c.x + s * 0.45, c.y - s * 0.55), egui::pos2(c.x + s * 0.95, c.y)],
                st,
            );
            painter.line_segment(
                [egui::pos2(c.x + s * 0.95, c.y), egui::pos2(c.x + s * 0.45, c.y + s * 0.55)],
                st,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + s * 0.18, c.y - s * 0.70),
                    egui::pos2(c.x - s * 0.18, c.y + s * 0.70),
                ],
                egui::Stroke::new(1.25, color),
            );
        }
        NavIcon::Help => {
            painter.circle_stroke(c, s * 0.85, st);
            painter.line_segment(
                [egui::pos2(c.x, c.y - s * 0.35), egui::pos2(c.x, c.y + s * 0.10)],
                st,
            );
            painter.circle_filled(egui::pos2(c.x, c.y + s * 0.42), 1.2, color);
        }
        NavIcon::ErrorLog => {
            let top = egui::pos2(c.x, c.y - s * 0.85);
            let bl = egui::pos2(c.x - s * 0.90, c.y + s * 0.78);
            let br = egui::pos2(c.x + s * 0.90, c.y + s * 0.78);
            painter.line_segment([top, bl], st);
            painter.line_segment([bl, br], st);
            painter.line_segment([br, top], st);
            painter.line_segment(
                [egui::pos2(c.x, c.y - s * 0.28), egui::pos2(c.x, c.y + s * 0.22)],
                st,
            );
            painter.circle_filled(egui::pos2(c.x, c.y + s * 0.50), 1.15, color);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn nav_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    width: f32,
    expanded: bool,
    icon: NavIcon,
    label: &str,
    active: bool,
    accent: egui::Color32,
    badge: Option<(&str, egui::Color32)>,
    tooltip: &str,
) -> egui::Response {
    let h = 32.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if active {
            blend_color(pal.card_bg, accent, 0.18)
        } else if hovered {
            pal.row_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        if fill != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(7), fill);
        }
        if pal.is_oled && (active || hovered) {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(if active { 1.25 } else { 1.0 }, if active { accent } else { pal.item_border }),
                egui::StrokeKind::Inside,
            );
        }
        if active {
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 2.5, rect.top() + 5.0),
                egui::pos2(rect.left() + 5.5, rect.bottom() - 5.0),
            );
            ui.painter()
                .rect_filled(bar, egui::CornerRadius::same(2), accent);
        }

        let icon_col = if active {
            accent
        } else if hovered {
            pal.text
        } else {
            pal.muted
        };
        let icon_cx = if expanded {
            rect.left() + 20.0
        } else {
            rect.center().x
        };
        let icon_rect =
            egui::Rect::from_center_size(egui::pos2(icon_cx, rect.center().y), egui::vec2(16.0, 16.0));
        paint_nav_icon(ui.painter(), icon_rect, icon, icon_col);

        if expanded {
            let txt_col = if active || hovered { pal.text } else { pal.muted };
            let g = ui.painter().layout_no_wrap(
                label.to_string(),
                egui::FontId::new(12.0, semibold_family()),
                txt_col,
            );
            let pos = egui::pos2(rect.left() + 36.0, rect.center().y - g.size().y * 0.5);
            ui.painter().galley(pos, g, txt_col);

            if let Some((btxt, bcol)) = badge {
                let bg = ui.painter().layout_no_wrap(
                    btxt.to_string(),
                    egui::FontId::new(10.0, semibold_family()),
                    bcol,
                );
                let bpos = egui::pos2(rect.right() - bg.size().x - 8.0, rect.center().y - bg.size().y * 0.5);
                ui.painter().galley(bpos, bg, bcol);
            }
        } else if let Some((_, bcol)) = badge {
            ui.painter()
                .circle_filled(egui::pos2(rect.right() - 8.0, rect.top() + 8.0), 3.5, bcol);
        }
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

fn view_icon(v: AppView) -> NavIcon {
    match v {
        AppView::Launch => NavIcon::Launch,
        AppView::Inspector => NavIcon::Inspector,
        AppView::Paths => NavIcon::Paths,
        AppView::Engines => NavIcon::Engines,
        AppView::LanNodes => NavIcon::LanNodes,
        AppView::Appearance => NavIcon::Appearance,
    }
}

/// Renders the WinUI 3 collapsible left Hamburger Navigation Rail.
pub(crate) fn render_nav_rail(
    ui: &mut egui::Ui,
    pal: UiPalette,
    avail_h: f32,
    input: &NavRailInput,
) -> NavRailAction {
    let mut act = NavRailAction::default();
    let anim_id = ui.make_persistent_id(("cc_nav_rail_open", "v16"));
    let t = ui.ctx().animate_bool_with_time(anim_id, input.expanded, 0.12);
    let rail_w = 50.0 + (188.0 - 50.0) * t;
    let show_labels = t > 0.55;
    let btn_w = (rail_w - 14.0).max(34.0);

    let border = if input.edit_mode { pal.edit_hl } else { pal.card_border };
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(7, 8))
        .show(ui, |ui| {
            ui.set_min_width(btn_w);
            ui.set_max_width(btn_w);
            ui.set_min_height((avail_h - 18.0).max(260.0));

            // Top Hamburger button
            if nav_button(
                ui,
                pal,
                btn_w,
                show_labels,
                NavIcon::Hamburger,
                "Navigation",
                false,
                pal.accent,
                None,
                if input.expanded {
                    "Collapse navigation menu"
                } else {
                    "Expand navigation menu"
                },
            )
            .clicked()
            {
                act.toggle_expanded = true;
            }

            ui.add_space(6.0);
            for &view in AppView::PRIMARY {
                let badge = if view == AppView::Inspector && input.has_unsaved {
                    Some(("*", egui::Color32::from_rgb(245, 158, 11)))
                } else {
                    None
                };
                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    view_icon(view),
                    view.label(),
                    input.active_view == view,
                    pal.accent,
                    badge,
                    view.tooltip(),
                )
                .clicked()
                {
                    act.select_view = Some(view);
                }
            }

            ui.add_space(6.0);
            ui.separator();
            if show_labels {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("SETUP")
                            .size(9.5)
                            .family(semibold_family())
                            .color(pal.muted),
                    )
                    .selectable(false),
                );
                ui.add_space(2.0);
            } else {
                ui.add_space(4.0);
            }

            for &view in AppView::SETUP {
                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    view_icon(view),
                    view.label(),
                    input.active_view == view,
                    pal.accent,
                    None,
                    view.tooltip(),
                )
                .clicked()
                {
                    act.select_view = Some(view);
                }
            }

            // Bottom Utility Dock: Edit Mode, Hints, Code/YAML, Help (Plus), Error Log
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let err_badge_text = if input.err_count > 0 {
                    Some(input.err_count.to_string())
                } else {
                    None
                };
                let err_col = if input.err_count > 0 {
                    egui::Color32::from_rgb(244, 63, 94)
                } else {
                    pal.accent
                };
                let err_badge = err_badge_text.as_deref().map(|s| (s, err_col));
                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    NavIcon::ErrorLog,
                    "Error Log",
                    input.show_error_log,
                    err_col,
                    err_badge,
                    "Toggle bottom Error Log panel",
                )
                .clicked()
                {
                    act.toggle_error_log = true;
                }

                if cfg!(feature = "plus")
                    && nav_button(
                        ui,
                        pal,
                        btn_w,
                        show_labels,
                        NavIcon::Help,
                        "Help Notes",
                        input.right_drawer == Some(RightDrawerTab::Help),
                        pal.accent,
                        None,
                        "Toggle right Help reference drawer",
                    )
                    .clicked()
                {
                    act.toggle_help_drawer = true;
                }

                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    NavIcon::Code,
                    "Code / YAML",
                    input.right_drawer == Some(RightDrawerTab::CodeYaml),
                    pal.accent,
                    None,
                    "Toggle live CLI & llama-swap YAML diff drawer",
                )
                .clicked()
                {
                    act.toggle_code_drawer = true;
                }

                let hints_col = egui::Color32::from_rgb(16, 185, 129);
                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    NavIcon::Hints,
                    if input.show_plain_hints { "Hints: ON" } else { "Hints: OFF" },
                    input.show_plain_hints,
                    hints_col,
                    None,
                    "Toggle plain-English parameter hints in the Inspector",
                )
                .clicked()
                {
                    act.toggle_hints = true;
                }

                if nav_button(
                    ui,
                    pal,
                    btn_w,
                    show_labels,
                    NavIcon::Edit,
                    if input.edit_mode { "Edit Mode: ON" } else { "Edit Mode" },
                    input.edit_mode,
                    pal.edit_hl,
                    None,
                    "Unlock or lock editing for Routing Sets, Families & Profiles",
                )
                .clicked()
                {
                    act.toggle_edit_mode = true;
                }

                ui.separator();
            });
        });

    act
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_views_partition_cleanly_between_primary_and_setup() {
        assert_eq!(AppView::PRIMARY.len(), 2);
        assert_eq!(AppView::SETUP.len(), 4);
        for &v in AppView::PRIMARY {
            assert!(!v.is_setup_page());
            assert!(!v.label().is_empty());
        }
        for &v in AppView::SETUP {
            assert!(v.is_setup_page());
            assert!(!v.label().is_empty());
        }
    }
}