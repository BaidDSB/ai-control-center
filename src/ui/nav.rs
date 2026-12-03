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

    #[allow(dead_code)]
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
    pub close_menu: bool,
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

/// Crisp painted [ ≡ ] Hamburger button placed at the top-left of Strip 1.
pub(crate) fn hamburger_toggle_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    open: bool,
    has_errors: bool,
    has_unsaved: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 26.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if open {
            blend_color(pal.card_bg, pal.accent, 0.20)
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

        let icon_col = if open {
            pal.accent
        } else if hovered {
            pal.text
        } else {
            pal.btn_idle_text
        };
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0));
        paint_nav_icon(ui.painter(), icon_rect, NavIcon::Hamburger, icon_col);

        if has_errors {
            ui.painter().circle_filled(
                egui::pos2(rect.right() - 5.0, rect.top() + 5.0),
                3.2,
                egui::Color32::from_rgb(244, 63, 94),
            );
        } else if has_unsaved {
            ui.painter().circle_filled(
                egui::pos2(rect.right() - 5.0, rect.top() + 5.0),
                3.0,
                egui::Color32::from_rgb(245, 158, 11),
            );
        }
    }
    resp.on_hover_text(if open {
        "Close navigation & setup menu (Esc)"
    } else {
        "Open menu: Setup pages (Paths, Engines, LAN, Appearance), Edit Mode, Hints, Code/YAML, Help & Error Log"
    })
}

#[allow(clippy::too_many_arguments)]
fn drawer_nav_item(
    ui: &mut egui::Ui,
    pal: UiPalette,
    width: f32,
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
                egui::Stroke::new(
                    if active { 1.25 } else { 1.0 },
                    if active { accent } else { pal.item_border },
                ),
                egui::StrokeKind::Inside,
            );
        } else if active {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.0, blend_color(pal.card_border, accent, 0.55)),
                egui::StrokeKind::Inside,
            );
        }
        if active {
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 3.0, rect.top() + 5.0),
                egui::pos2(rect.left() + 6.0, rect.bottom() - 5.0),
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
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            egui::vec2(15.0, 15.0),
        );
        paint_nav_icon(ui.painter(), icon_rect, icon, icon_col);

        let txt_col = if active || hovered {
            pal.text
        } else {
            pal.muted
        };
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
                egui::FontId::new(10.5, semibold_family()),
                bcol,
            );
            let bpos = egui::pos2(
                rect.right() - bg.size().x - 8.0,
                rect.center().y - bg.size().y * 0.5,
            );
            ui.painter().galley(bpos, bg, bcol);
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

fn section_heading(ui: &mut egui::Ui, pal: UiPalette, text: &str) {
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(10.0)
                .family(semibold_family())
                .color(pal.muted),
        )
        .selectable(false),
    );
    ui.add_space(2.0);
}

/// True collapsible WinUI 3 Left Hamburger Panel.
/// Renders NOTHING (0 px) when `input.expanded == false`.
pub(crate) fn render_hamburger_drawer(
    ui: &mut egui::Ui,
    pal: UiPalette,
    input: &NavRailInput,
) -> NavRailAction {
    let mut act = NavRailAction::default();
    if !input.expanded {
        return act;
    }

    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        act.close_menu = true;
    }

    let border = if input.edit_mode {
        pal.edit_hl
    } else {
        pal.card_border
    };

    egui::Panel::left("cc_hamburger_drawer")
        .resizable(false)
        .default_size(226.0)
        .min_size(226.0)
        .max_size(226.0)
        .frame(
            egui::Frame::new()
                .fill(pal.card_bg)
                .stroke(egui::Stroke::new(1.0, border))
                .inner_margin(egui::Margin::symmetric(10, 10)),
        )
        .show(ui, |ui| {
            let item_w = (ui.available_width() - 2.0).max(160.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("MENU")
                            .size(12.0)
                            .family(semibold_family())
                            .color(pal.text),
                    )
                    .selectable(false),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("X")
                        .on_hover_text("Close menu (Esc)")
                        .clicked()
                    {
                        act.close_menu = true;
                    }
                });
            });

            ui.add_space(4.0);
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("cc_hamburger_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    section_heading(ui, pal, "WORKSPACE");
                    for &view in AppView::PRIMARY {
                        let badge = if view == AppView::Inspector && input.has_unsaved {
                            Some(("*", egui::Color32::from_rgb(245, 158, 11)))
                        } else {
                            None
                        };
                        if drawer_nav_item(
                            ui,
                            pal,
                            item_w,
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
                            act.close_menu = true;
                        }
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    section_heading(ui, pal, "SETUP");
                    for &view in AppView::SETUP {
                        if drawer_nav_item(
                            ui,
                            pal,
                            item_w,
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
                            act.close_menu = true;
                        }
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    section_heading(ui, pal, "MODE & PANELS");

                    let edit_badge = if input.edit_mode {
                        Some(("ON", pal.edit_hl))
                    } else {
                        Some(("OFF", pal.muted))
                    };
                    if drawer_nav_item(
                        ui,
                        pal,
                        item_w,
                        NavIcon::Edit,
                        "Edit Mode",
                        input.edit_mode,
                        pal.edit_hl,
                        edit_badge,
                        "Unlock or lock editing for Routing Sets, Model Groups & Sub-Profiles",
                    )
                    .clicked()
                    {
                        act.toggle_edit_mode = true;
                    }

                    let hints_col = egui::Color32::from_rgb(16, 185, 129);
                    let hints_badge = if input.show_plain_hints {
                        Some(("ON", hints_col))
                    } else {
                        Some(("OFF", pal.muted))
                    };
                    if drawer_nav_item(
                        ui,
                        pal,
                        item_w,
                        NavIcon::Hints,
                        "Parameter Hints",
                        input.show_plain_hints,
                        hints_col,
                        hints_badge,
                        "Toggle plain-English parameter hints in the Profile Inspector",
                    )
                    .clicked()
                    {
                        act.toggle_hints = true;
                    }

                    if drawer_nav_item(
                        ui,
                        pal,
                        item_w,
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

                    if cfg!(feature = "plus")
                        && drawer_nav_item(
                            ui,
                            pal,
                            item_w,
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

                    let err_badge_txt = if input.err_count > 0 {
                        Some(input.err_count.to_string())
                    } else {
                        None
                    };
                    let err_col = if input.err_count > 0 {
                        egui::Color32::from_rgb(244, 63, 94)
                    } else {
                        pal.accent
                    };
                    let err_badge = err_badge_txt.as_deref().map(|s| (s, err_col));
                    if drawer_nav_item(
                        ui,
                        pal,
                        item_w,
                        NavIcon::ErrorLog,
                        "Error Log",
                        input.show_error_log,
                        err_col,
                        err_badge,
                        "Toggle bottom Error & Diagnostics Log panel",
                    )
                    .clicked()
                    {
                        act.toggle_error_log = true;
                    }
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