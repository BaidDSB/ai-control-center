use super::drawer::RightDrawerTab;
use super::fonts::semibold_family;
use super::theme::{blend_color, UiPalette};
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum AppView {
    Dashboard,
    Paths,
    Engines,
    LanNodes,
    Appearance,
}

impl AppView {
    pub(crate) const SETUP: &'static [AppView] = &[
        AppView::Paths,
        AppView::Engines,
        AppView::LanNodes,
        AppView::Appearance,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            AppView::Dashboard => "Main Dashboard",
            AppView::Paths => "Paths & Folders",
            AppView::Engines => "Engines & Schemas",
            AppView::LanNodes => "LAN & Nodes",
            AppView::Appearance => "Appearance",
        }
    }

    pub(crate) fn tooltip(self) -> &'static str {
        match self {
            AppView::Dashboard => "Return to Launch, Routing Sets, Model Groups & Profile Inspector",
            AppView::Paths => "Global paths, folders, Frontend, Ports & Companion Services",
            AppView::Engines => "Engine Families, Versions, Probe Flags & engine_schemas.toml",
            AppView::LanNodes => "Secondary Node & LAN RPC / Peer orchestration",
            AppView::Appearance => "Surface theme (True OLED / Dark / Light), per-theme accents & hints",
        }
    }

    pub(crate) fn is_setup_page(self) -> bool {
        !matches!(self, AppView::Dashboard)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavIcon {
    Hamburger,
    Back,
    Paths,
    Engines,
    LanNodes,
    Appearance,
    Edit,
    Hints,
    Code,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AutoUnloadDraft {
    pub enabled: bool,
    pub minutes: u32,
    pub seconds: u32,
}

impl AutoUnloadDraft {
    pub(crate) fn from_config(enabled: bool, total_seconds: u32) -> Self {
        Self {
            enabled,
            minutes: total_seconds / 60,
            seconds: total_seconds % 60,
        }
    }

    pub(crate) fn total_seconds(self) -> u32 {
        self.minutes
            .min(720)
            .saturating_mul(60)
            .saturating_add(self.seconds.min(59))
    }
}

pub(crate) fn format_mm_ss(total_secs: u32) -> String {
    let m = total_secs / 60;
    let s = total_secs % 60;
    format!("{m:02}:{s:02}")
}

pub(crate) struct NavRailInput {
    pub active_view: AppView,
    pub expanded: bool,
    pub edit_mode: bool,
    pub show_plain_hints: bool,
    pub right_drawer: Option<RightDrawerTab>,
    pub auto_unload_enabled: bool,
    pub auto_unload_seconds: u32,
    pub auto_unload_remaining_secs: Option<u32>,
}

#[derive(Default)]
pub(crate) struct NavRailAction {
    pub select_view: Option<AppView>,
    pub close_menu: bool,
    pub toggle_edit_mode: bool,
    pub toggle_hints: bool,
    pub toggle_code_drawer: bool,
    pub toggle_help_drawer: bool,
    pub save_auto_unload: Option<(bool, u32)>,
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
        NavIcon::Back => {
            painter.line_segment([egui::pos2(c.x + s * 0.85, c.y), egui::pos2(c.x - s * 0.75, c.y)], st);
            painter.line_segment(
                [egui::pos2(c.x - s * 0.15, c.y - s * 0.65), egui::pos2(c.x - s * 0.80, c.y)],
                st,
            );
            painter.line_segment(
                [egui::pos2(c.x - s * 0.80, c.y), egui::pos2(c.x - s * 0.15, c.y + s * 0.65)],
                st,
            );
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
    }
}

/// Crisp painted [ ≡ ] Hamburger button placed at the top-left of Strip 1.
pub(crate) fn hamburger_toggle_button(
    ui: &mut egui::Ui,
    pal: UiPalette,
    open: bool,
    has_errors: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(26.0, 22.0), egui::Sense::click());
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
        }
    }
    resp.on_hover_text(if open {
        "Close menu (Esc)"
    } else {
        "Open menu: Setup pages (Paths, Engines, LAN, Appearance), Edit Mode, Hints, Code/YAML & Help"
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
        let hover_t = ui.ctx().animate_bool_with_time(
            ui.make_persistent_id(("cc_nav_hov", label)),
            hovered,
            0.08,
        );
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if active {
            blend_color(pal.card_bg, accent, 0.15 + 0.05 * hover_t)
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
        if pal.is_oled && (active || hovered) {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(6),
                egui::Stroke::new(
                    if active { 1.2 } else { 1.0 },
                    if active { accent } else { pal.item_border },
                ),
                egui::StrokeKind::Inside,
            );
        } else if active {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(6),
                egui::Stroke::new(1.0, blend_color(pal.card_border, accent, 0.45)),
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
        AppView::Dashboard => NavIcon::Back,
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
    auto_unload_draft: &mut AutoUnloadDraft,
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
                .shadow(if pal.is_oled {
                    egui::Shadow::NONE
                } else {
                    egui::Shadow {
                        offset: [4, 0],
                        blur: 14,
                        spread: 0,
                        color: pal.shadow_color,
                    }
                })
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
                    if input.active_view.is_setup_page() {
                        ui.add_space(4.0);
                        if drawer_nav_item(
                            ui,
                            pal,
                            item_w,
                            NavIcon::Back,
                            "Back to Main",
                            false,
                            pal.accent,
                            None,
                            AppView::Dashboard.tooltip(),
                        )
                        .clicked()
                        {
                            act.select_view = Some(AppView::Dashboard);
                        }
                        ui.add_space(4.0);
                        ui.separator();
                    }

                    section_heading(ui, pal, "SETUP");
                    for &view in AppView::SETUP {
                        let is_active = input.active_view == view;
                        if drawer_nav_item(
                            ui,
                            pal,
                            item_w,
                            view_icon(view),
                            view.label(),
                            is_active,
                            pal.accent,
                            None,
                            view.tooltip(),
                        )
                        .clicked()
                        {
                            act.select_view = Some(if is_active {
                                AppView::Dashboard
                            } else {
                                view
                            });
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

                    ui.add_space(6.0);
                    ui.separator();
                    section_heading(ui, pal, "AUTO-UNLOAD");

                    egui::Frame::new()
                        .fill(pal.well_bg)
                        .stroke(egui::Stroke::new(1.0, pal.item_border))
                        .corner_radius(egui::CornerRadius::same(7))
                        .inner_margin(egui::Margin::symmetric(8, 7))
                        .show(ui, |ui| {
                            let card_in_w = (item_w - 18.0).max(140.0);
                            ui.set_min_width(card_in_w);
                            ui.set_max_width(card_in_w);

                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new("Idle Dismount")
                                            .size(11.5)
                                            .family(semibold_family())
                                            .color(pal.text),
                                    )
                                    .selectable(false),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if super::widgets::capsule_toggle(
                                            ui,
                                            pal,
                                            &mut auto_unload_draft.enabled,
                                        )
                                        .on_hover_text(
                                            "Enable or disable global idle auto-unload immediately",
                                        )
                                        .changed()
                                        {
                                            let secs = auto_unload_draft.total_seconds();
                                            let eff_en = auto_unload_draft.enabled && secs > 0;
                                            auto_unload_draft.enabled = eff_en;
                                            act.save_auto_unload = Some((eff_en, secs));
                                        }
                                    },
                                );
                            });

                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [72.0, 22.0],
                                    egui::DragValue::new(&mut auto_unload_draft.minutes)
                                        .range(0..=720)
                                        .speed(1)
                                        .suffix(" m"),
                                )
                                .on_hover_text("Minutes before auto-unload (click to type exact number)");
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(":")
                                            .size(12.0)
                                            .family(semibold_family())
                                            .color(pal.muted),
                                    )
                                    .selectable(false),
                                );
                                ui.add_sized(
                                    [72.0, 22.0],
                                    egui::DragValue::new(&mut auto_unload_draft.seconds)
                                        .range(0..=59)
                                        .speed(1)
                                        .suffix(" s"),
                                )
                                .on_hover_text("Seconds before auto-unload (0-59, click to type exact number)");
                            });

                            let draft_secs = auto_unload_draft.total_seconds();
                            let is_dirty = draft_secs != input.auto_unload_seconds
                                || auto_unload_draft.enabled != input.auto_unload_enabled;

                            ui.add_space(5.0);
                            let save_lbl = if draft_secs == 0 {
                                "Save (Disable)"
                            } else if !input.auto_unload_enabled {
                                "Save & Enable"
                            } else if is_dirty {
                                "Save Timer"
                            } else {
                                "Saved"
                            };
                            let emphasize = is_dirty || (!input.auto_unload_enabled && draft_secs > 0);
                            let btn = if emphasize {
                                if pal.is_oled {
                                    egui::Button::new(
                                        egui::RichText::new(save_lbl)
                                            .size(11.0)
                                            .family(semibold_family())
                                            .color(pal.accent),
                                    )
                                    .fill(egui::Color32::BLACK)
                                    .stroke(egui::Stroke::new(1.2, pal.accent))
                                    .corner_radius(egui::CornerRadius::same(6))
                                } else {
                                    egui::Button::new(
                                        egui::RichText::new(save_lbl)
                                            .size(11.0)
                                            .family(semibold_family())
                                            .color(super::theme::contrast_on(pal.accent)),
                                    )
                                    .fill(pal.accent)
                                    .corner_radius(egui::CornerRadius::same(6))
                                }
                            } else {
                                egui::Button::new(
                                    egui::RichText::new(save_lbl)
                                        .size(11.0)
                                        .family(semibold_family())
                                        .color(pal.muted),
                                )
                                .fill(if pal.is_oled {
                                    egui::Color32::BLACK
                                } else {
                                    pal.btn_idle
                                })
                                .stroke(egui::Stroke::new(1.0, pal.item_border))
                                .corner_radius(egui::CornerRadius::same(6))
                            };
                            if ui
                                .add_sized([card_in_w, 24.0], btn)
                                .on_hover_text(
                                    "Save exact MM:SS, enable Auto-Unload, and sync live llama-swap.yaml immediately.",
                                )
                                .clicked()
                            {
                                let enable_now = draft_secs > 0;
                                auto_unload_draft.enabled = enable_now;
                                act.save_auto_unload = Some((enable_now, draft_secs));
                            }

                            ui.add_space(4.0);
                            let footer_txt = if !input.auto_unload_enabled || input.auto_unload_seconds == 0 {
                                "Status: Disabled".to_string()
                            } else if let Some(rem) = input.auto_unload_remaining_secs {
                                format!("Direct idle left: {}", format_mm_ss(rem))
                            } else {
                                format!(
                                    "Active: {} (TTL + Direct)",
                                    format_mm_ss(input.auto_unload_seconds)
                                )
                            };
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(footer_txt)
                                        .size(10.0)
                                        .monospace()
                                        .color(pal.muted),
                                )
                                .selectable(false),
                            );
                        });

                });
        });

    act
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_views_expose_setup_pages_cleanly() {
        assert!(!AppView::Dashboard.is_setup_page());
        assert_eq!(AppView::SETUP.len(), 4);
        for &v in AppView::SETUP {
            assert!(v.is_setup_page());
            assert!(!v.label().is_empty());
        }
    }

    #[test]
    fn auto_unload_draft_roundtrips_mm_ss() {
        let d = AutoUnloadDraft::from_config(true, 600);
        assert_eq!((d.minutes, d.seconds), (10, 0));
        assert_eq!(d.total_seconds(), 600);
        assert_eq!(format_mm_ss(d.total_seconds()), "10:00");

        let d2 = AutoUnloadDraft::from_config(true, 455);
        assert_eq!((d2.minutes, d2.seconds), (7, 35));
        assert_eq!(d2.total_seconds(), 455);
        assert_eq!(format_mm_ss(d2.total_seconds()), "07:35");
    }
}