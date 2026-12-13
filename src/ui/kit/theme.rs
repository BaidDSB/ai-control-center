//! MODULE: src/ui/kit/theme.rs
//! OWNS: Classic 1.9 & Modern 2.0 palettes (OLED Black, Dark Grey, Warm Light) + egui 0.37 sync.
//! DEPENDS_ON: config::{ThemeMode, UiStyle}, eframe::egui
//! INVARIANTS: Classic 1.9 OLED keeps every surface pure #000000; switching styles resets spacing cleanly.
//! TESTS: tests/ui_kit_tests.rs

use crate::config::{ThemeMode, UiStyle};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle, Theme, Visuals};

pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Sky", [56, 189, 248]),
    ("Cobalt", [59, 130, 246]),
    ("Deep Blue", [29, 78, 216]),
    ("Emerald", [16, 185, 129]),
    ("Amber", [245, 158, 11]),
    ("Coral", [249, 115, 22]),
    ("Violet", [168, 85, 247]),
    ("Rose", [244, 63, 94]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub mode: ThemeMode,
    pub ui_style: UiStyle,
    pub edit_mode: bool,
    pub is_light: bool,
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_recessed: Color32,
    pub bg_hover: Color32,
    pub bg_active: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
}

pub fn rgb_to_color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn contrast_text_on(bg: Color32) -> Color32 {
    let lum = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
    if lum > 152.0 { Color32::from_rgb(24, 22, 19) } else { Color32::WHITE }
}

fn blend(base: Color32, tint: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    let r = (f32::from(base.r()) * (1.0 - f) + f32::from(tint.r()) * f).round() as u8;
    let g = (f32::from(base.g()) * (1.0 - f) + f32::from(tint.g()) * f).round() as u8;
    let b = (f32::from(base.b()) * (1.0 - f) + f32::from(tint.b()) * f).round() as u8;
    Color32::from_rgb(r, g, b)
}

impl Palette {
    pub fn for_theme(mode: ThemeMode, accent_rgb: [u8; 3]) -> Self {
        Self::for_style(mode, accent_rgb, UiStyle::Modern20, false)
    }

    pub fn for_style(mode: ThemeMode, accent_rgb: [u8; 3], ui_style: UiStyle, edit_mode: bool) -> Self {
        if ui_style == UiStyle::Classic19 {
            Self::classic_19(mode, accent_rgb, edit_mode)
        } else {
            Self::modern_20(mode, accent_rgb, edit_mode)
        }
    }

    fn classic_19(mode: ThemeMode, accent_rgb: [u8; 3], edit_mode: bool) -> Self {
        let accent = rgb_to_color32(accent_rgb);
        let on_accent = contrast_text_on(accent);
        let w = Color32::WHITE;
        match mode {
            ThemeMode::OledBlack => Self {
                mode, ui_style: UiStyle::Classic19, edit_mode, is_light: false,
                bg_canvas: Color32::BLACK, bg_panel: Color32::BLACK, bg_card: Color32::BLACK,
                bg_recessed: Color32::BLACK, bg_hover: Color32::BLACK, bg_active: Color32::BLACK,
                border: if edit_mode { w } else { blend(Color32::from_rgb(30, 34, 44), accent, 0.12) },
                border_strong: if edit_mode { w } else { blend(Color32::from_rgb(38, 43, 54), accent, 0.28) },
                text_primary: if edit_mode { w } else { Color32::from_rgb(242, 244, 248) },
                text_secondary: if edit_mode { Color32::from_rgb(212, 216, 226) } else { Color32::from_rgb(190, 196, 210) },
                text_muted: if edit_mode { Color32::from_rgb(186, 190, 202) } else { Color32::from_rgb(142, 150, 166) },
                accent, accent_soft: Color32::BLACK, on_accent,
                success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
            },
            ThemeMode::DarkGrey => {
                let card = if edit_mode { Color32::from_rgb(31, 34, 40) } else { Color32::from_rgb(27, 30, 37) };
                Self {
                    mode, ui_style: UiStyle::Classic19, edit_mode, is_light: false,
                    bg_canvas: Color32::from_rgb(19, 21, 26), bg_panel: Color32::from_rgb(21, 23, 29),
                    bg_card: card, bg_recessed: Color32::from_rgb(16, 18, 23),
                    bg_hover: if edit_mode { Color32::from_rgb(42, 46, 55) } else { Color32::from_rgb(36, 40, 50) },
                    bg_active: blend(Color32::from_rgb(32, 36, 45), accent, 0.22),
                    border: if edit_mode { w } else { Color32::from_rgb(43, 48, 60) },
                    border_strong: if edit_mode { w } else { Color32::from_rgb(66, 74, 90) },
                    text_primary: if edit_mode { w } else { Color32::from_rgb(242, 244, 248) },
                    text_secondary: Color32::from_rgb(196, 202, 214), text_muted: Color32::from_rgb(148, 156, 174),
                    accent, accent_soft: blend(card, accent, 0.18), on_accent,
                    success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                    danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
                }
            }
            ThemeMode::WarmLight => {
                let paper = Color32::from_rgb(247, 241, 230); // #F7F1E6
                let ink = Color32::from_rgb(31, 29, 26);
                Self {
                    mode, ui_style: UiStyle::Classic19, edit_mode, is_light: true,
                    bg_canvas: Color32::from_rgb(235, 228, 214), bg_panel: Color32::from_rgb(239, 232, 218),
                    bg_card: paper, bg_recessed: Color32::from_rgb(230, 222, 201),
                    bg_hover: Color32::from_rgb(235, 226, 210), bg_active: blend(paper, accent, 0.14),
                    border: if edit_mode { ink } else { Color32::from_rgb(214, 205, 190) },
                    border_strong: if edit_mode { ink } else { Color32::from_rgb(156, 147, 132) },
                    text_primary: ink, text_secondary: Color32::from_rgb(76, 70, 62),
                    text_muted: Color32::from_rgb(108, 100, 88),
                    accent, accent_soft: blend(paper, accent, 0.12), on_accent,
                    success: Color32::from_rgb(16, 145, 98), warning: Color32::from_rgb(180, 83, 9),
                    danger: Color32::from_rgb(190, 24, 60), info: Color32::from_rgb(29, 78, 216),
                }
            }
        }
    }

    fn modern_20(mode: ThemeMode, accent_rgb: [u8; 3], edit_mode: bool) -> Self {
        let accent = rgb_to_color32(accent_rgb);
        let on_accent = contrast_text_on(accent);
        match mode {
            ThemeMode::OledBlack => Self {
                mode, ui_style: UiStyle::Modern20, edit_mode, is_light: false,
                bg_canvas: Color32::BLACK, bg_panel: Color32::BLACK,
                bg_card: Color32::from_rgb(9, 10, 13), bg_recessed: Color32::from_rgb(4, 5, 7),
                bg_hover: Color32::from_rgb(20, 22, 27), bg_active: Color32::from_rgb(28, 31, 38),
                border: Color32::from_rgb(38, 40, 46), border_strong: Color32::from_rgb(66, 70, 80),
                text_primary: Color32::from_rgb(242, 244, 248), text_secondary: Color32::from_rgb(176, 182, 194),
                text_muted: Color32::from_rgb(116, 122, 134),
                accent, accent_soft: accent.gamma_multiply(0.18), on_accent,
                success: Color32::from_rgb(34, 197, 94), warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68), info: Color32::from_rgb(56, 189, 248),
            },
            ThemeMode::DarkGrey => Self {
                mode, ui_style: UiStyle::Modern20, edit_mode, is_light: false,
                bg_canvas: Color32::from_rgb(22, 24, 29), bg_panel: Color32::from_rgb(27, 30, 36),
                bg_card: Color32::from_rgb(34, 38, 46), bg_recessed: Color32::from_rgb(18, 20, 25),
                bg_hover: Color32::from_rgb(44, 49, 59), bg_active: Color32::from_rgb(53, 59, 71),
                border: Color32::from_rgb(56, 62, 74), border_strong: Color32::from_rgb(84, 92, 108),
                text_primary: Color32::from_rgb(238, 241, 246), text_secondary: Color32::from_rgb(174, 182, 196),
                text_muted: Color32::from_rgb(122, 130, 145),
                accent, accent_soft: accent.gamma_multiply(0.20), on_accent,
                success: Color32::from_rgb(52, 211, 153), warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113), info: Color32::from_rgb(96, 165, 250),
            },
            ThemeMode::WarmLight => Self {
                mode, ui_style: UiStyle::Modern20, edit_mode, is_light: true,
                bg_canvas: Color32::from_rgb(244, 241, 234), bg_panel: Color32::from_rgb(238, 234, 226),
                bg_card: Color32::from_rgb(251, 249, 244), bg_recessed: Color32::from_rgb(229, 224, 214),
                bg_hover: Color32::from_rgb(222, 216, 205), bg_active: Color32::from_rgb(212, 206, 194),
                border: Color32::from_rgb(198, 191, 179), border_strong: Color32::from_rgb(156, 148, 136),
                text_primary: Color32::from_rgb(26, 25, 23), text_secondary: Color32::from_rgb(76, 73, 67),
                text_muted: Color32::from_rgb(120, 115, 106),
                accent, accent_soft: accent.gamma_multiply(0.16), on_accent,
                success: Color32::from_rgb(21, 128, 61), warning: Color32::from_rgb(180, 83, 9),
                danger: Color32::from_rgb(185, 28, 28), info: Color32::from_rgb(29, 78, 216),
            },
        }
    }
}

pub fn apply_palette_to_ctx(ctx: &egui::Context, pal: &Palette) {
    let base_theme = if pal.is_light { Theme::Light } else { Theme::Dark };
    let mut visuals = if pal.is_light { Visuals::light() } else { Visuals::dark() };
    let is_classic = pal.ui_style == UiStyle::Classic19;
    let is_oled = pal.mode == ThemeMode::OledBlack;
    let active_accent = if is_classic && pal.edit_mode {
        if pal.is_light { Color32::from_rgb(32, 28, 24) } else { Color32::WHITE }
    } else {
        pal.accent
    };

    visuals.panel_fill = pal.bg_canvas;
    visuals.window_fill = pal.bg_card;
    visuals.faint_bg_color = pal.bg_recessed;
    visuals.extreme_bg_color = pal.bg_recessed;
    visuals.code_bg_color = pal.bg_recessed;
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(if is_classic { 10 } else { 8 });
    visuals.menu_corner_radius = CornerRadius::same(6);
    if is_oled {
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
    }

    visuals.override_text_color = if is_classic { None } else { Some(pal.text_primary) };
    visuals.hyperlink_color = active_accent;
    visuals.warn_fg_color = pal.warning;
    visuals.error_fg_color = pal.danger;
    visuals.selection.bg_fill = if is_classic { active_accent } else { pal.accent_soft };
    visuals.selection.stroke = Stroke::new(1.0, if is_classic { contrast_text_on(active_accent) } else { active_accent });

    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_recessed;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, if is_classic { pal.text_primary } else { pal.text_secondary });
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(if is_classic { 8 } else { 6 });

    visuals.widgets.inactive.bg_fill = pal.bg_card;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = pal.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(
        if is_classic && is_oled { 1.25 } else { 1.0 },
        if is_classic { active_accent } else { pal.border_strong },
    );
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.25, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = if is_classic && !is_oled { active_accent } else { pal.bg_active };
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(if is_classic && is_oled { 1.5 } else { 1.0 }, active_accent);
    visuals.widgets.active.fg_stroke = Stroke::new(
        1.5,
        if is_classic && is_oled { active_accent }
        else if is_classic { contrast_text_on(active_accent) }
        else { pal.text_primary },
    );
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = pal.bg_hover;
    visuals.widgets.open.weak_bg_fill = pal.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, active_accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    let mut style = egui::Style { visuals, ..egui::Style::default() };
    if is_classic {
        style.text_styles.insert(TextStyle::Heading, FontId::proportional(14.5));
        style.text_styles.insert(TextStyle::Body, FontId::proportional(11.5));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(11.5));
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(10.5));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(9.5));
        style.spacing.item_spacing = egui::vec2(6.0, 3.5);
        style.spacing.button_padding = egui::vec2(8.0, 2.5);
        style.spacing.interact_size.y = 20.0;
        style.spacing.window_margin = Margin::same(8);
        let mut scroll = egui::style::ScrollStyle::floating();
        scroll.bar_width = 5.0;
        scroll.floating_width = 3.5;
        style.spacing.scroll = scroll;
    }

    ctx.set_theme(base_theme);
    ctx.set_style_of(base_theme, style);
}