//! MODULE: src/ui/kit/theme.rs
//! OWNS: Exact v1.9.0 OLED Black (#000000), Dark Grey, and Warm Matte Light (#F7F1E6) palettes + egui sync.
//! DEPENDS_ON: config::{ThemeMode, UiStyle}, eframe::egui
//! INVARIANTS: OLED Black keeps every surface pure #000000 with 1px accent-tinted outlines and exact v1.9.0 typography.
//! TESTS: tests/ui_kit_tests.rs

use crate::config::{ThemeMode, UiStyle};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle, Theme, Visuals};

pub const ACCENT_SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Violet", [139, 92, 246]),
    ("Rose", [244, 63, 94]),
    ("Amber", [245, 158, 11]),
    ("Yellow", [250, 204, 21]),
    ("Cyan", [6, 182, 212]),
    ("Emerald", [16, 185, 129]),
    ("Blue", [59, 130, 246]),
    ("Sky", [56, 189, 248]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub mode: ThemeMode,
    pub ui_style: UiStyle,
    pub edit_mode: bool,
    pub is_oled: bool,
    pub is_light: bool,
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_recessed: Color32,
    pub bg_hover: Color32,
    pub bg_active: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub card_top_hl: Color32,
    pub shadow_color: Color32,
    pub item_bg: Color32,
    pub item_border: Color32,
    pub item_sel_bg: Color32,
    pub item_sel_border: Color32,
    pub btn_idle: Color32,
    pub btn_idle_text: Color32,
    pub edit_hl: Color32,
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
    if lum > 155.0 { Color32::from_rgb(24, 22, 19) } else { Color32::WHITE }
}

pub fn blend_color(base: Color32, tint: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    let r = (f32::from(base.r()) * (1.0 - f) + f32::from(tint.r()) * f).round() as u8;
    let g = (f32::from(base.g()) * (1.0 - f) + f32::from(tint.g()) * f).round() as u8;
    let b = (f32::from(base.b()) * (1.0 - f) + f32::from(tint.b()) * f).round() as u8;
    Color32::from_rgb(r, g, b)
}

impl Palette {
    pub fn for_theme(mode: ThemeMode, accent_rgb: [u8; 3]) -> Self {
        Self::for_style(mode, accent_rgb, UiStyle::Classic19, false)
    }

    pub fn for_style(mode: ThemeMode, accent_rgb: [u8; 3], ui_style: UiStyle, edit_mode: bool) -> Self {
        let accent = rgb_to_color32(accent_rgb);
        let on_accent = contrast_text_on(accent);
        let w = Color32::WHITE;
        match mode {
            ThemeMode::OledBlack if edit_mode => Self {
                mode, ui_style, edit_mode: true, is_oled: true, is_light: false,
                bg_canvas: Color32::BLACK, bg_panel: Color32::BLACK, bg_card: Color32::BLACK,
                bg_recessed: Color32::BLACK, bg_hover: Color32::BLACK, bg_active: Color32::BLACK,
                border: w, border_strong: w, card_top_hl: w, shadow_color: Color32::TRANSPARENT,
                item_bg: Color32::BLACK, item_border: Color32::from_rgb(140, 144, 156),
                item_sel_bg: Color32::BLACK, item_sel_border: w,
                btn_idle: Color32::BLACK, btn_idle_text: w, edit_hl: w,
                text_primary: w, text_secondary: Color32::from_rgb(212, 216, 226),
                text_muted: Color32::from_rgb(186, 190, 202),
                accent, accent_soft: Color32::BLACK, on_accent,
                success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
            },
            ThemeMode::OledBlack => {
                let card_b = blend_color(Color32::from_rgb(30, 34, 44), accent, 0.12);
                let item_b = blend_color(Color32::from_rgb(38, 43, 54), accent, 0.08);
                Self {
                    mode, ui_style, edit_mode: false, is_oled: true, is_light: false,
                    bg_canvas: Color32::BLACK, bg_panel: Color32::BLACK, bg_card: Color32::BLACK,
                    bg_recessed: Color32::BLACK, bg_hover: Color32::BLACK, bg_active: Color32::BLACK,
                    border: card_b, border_strong: blend_color(card_b, accent, 0.25),
                    card_top_hl: blend_color(card_b, accent, 0.20), shadow_color: Color32::TRANSPARENT,
                    item_bg: Color32::BLACK, item_border: item_b,
                    item_sel_bg: Color32::BLACK, item_sel_border: accent,
                    btn_idle: Color32::BLACK, btn_idle_text: Color32::from_rgb(234, 238, 246), edit_hl: w,
                    text_primary: Color32::from_rgb(242, 244, 248),
                    text_secondary: Color32::from_rgb(196, 202, 214),
                    text_muted: Color32::from_rgb(142, 150, 166),
                    accent, accent_soft: Color32::BLACK, on_accent,
                    success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                    danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
                }
            }
            ThemeMode::DarkGrey if edit_mode => Self {
                mode, ui_style, edit_mode: true, is_oled: false, is_light: false,
                bg_canvas: Color32::from_rgb(20, 22, 26), bg_panel: Color32::from_rgb(20, 22, 26),
                bg_card: Color32::from_rgb(31, 34, 40), bg_recessed: Color32::from_rgb(16, 18, 22),
                bg_hover: Color32::from_rgb(42, 46, 55), bg_active: Color32::from_rgb(56, 61, 72),
                border: w, border_strong: w, card_top_hl: Color32::from_rgb(190, 196, 210),
                shadow_color: Color32::from_black_alpha(72),
                item_bg: Color32::from_rgb(38, 42, 50), item_border: Color32::from_rgb(140, 145, 158),
                item_sel_bg: Color32::from_rgb(56, 61, 72), item_sel_border: w,
                btn_idle: Color32::from_rgb(44, 48, 57), btn_idle_text: w, edit_hl: w,
                text_primary: w, text_secondary: Color32::from_rgb(212, 216, 226),
                text_muted: Color32::from_rgb(192, 196, 208),
                accent, accent_soft: Color32::from_rgb(56, 61, 72), on_accent,
                success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
            },
            ThemeMode::DarkGrey => {
                let item_bg = Color32::from_rgb(32, 36, 45);
                let sel_bg = blend_color(item_bg, accent, 0.18);
                Self {
                    mode, ui_style, edit_mode: false, is_oled: false, is_light: false,
                    bg_canvas: Color32::from_rgb(19, 21, 26), bg_panel: Color32::from_rgb(19, 21, 26),
                    bg_card: Color32::from_rgb(27, 30, 37), bg_recessed: Color32::from_rgb(21, 23, 29),
                    bg_hover: Color32::from_rgb(36, 40, 50), bg_active: sel_bg,
                    border: Color32::from_rgb(43, 48, 60), border_strong: Color32::from_rgb(66, 74, 90),
                    card_top_hl: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                    shadow_color: Color32::from_black_alpha(58),
                    item_bg, item_border: Color32::from_rgb(48, 54, 66),
                    item_sel_bg: sel_bg, item_sel_border: accent,
                    btn_idle: Color32::from_rgb(38, 42, 52), btn_idle_text: Color32::from_rgb(236, 240, 248),
                    edit_hl: w,
                    text_primary: Color32::from_rgb(242, 244, 248),
                    text_secondary: Color32::from_rgb(196, 202, 214),
                    text_muted: Color32::from_rgb(148, 156, 174),
                    accent, accent_soft: sel_bg, on_accent,
                    success: Color32::from_rgb(16, 185, 129), warning: Color32::from_rgb(245, 158, 11),
                    danger: Color32::from_rgb(244, 63, 94), info: Color32::from_rgb(59, 130, 246),
                }
            }
            ThemeMode::WarmLight if edit_mode => {
                let ink = Color32::from_rgb(32, 28, 24);
                Self {
                    mode, ui_style, edit_mode: true, is_oled: false, is_light: true,
                    bg_canvas: Color32::from_rgb(237, 229, 215), bg_panel: Color32::from_rgb(237, 229, 215),
                    bg_card: Color32::from_rgb(247, 241, 230), bg_recessed: Color32::from_rgb(230, 222, 201),
                    bg_hover: Color32::from_rgb(236, 227, 211), bg_active: Color32::from_rgb(224, 215, 199),
                    border: ink, border_strong: ink, card_top_hl: Color32::from_rgb(255, 251, 242),
                    shadow_color: Color32::from_rgba_unmultiplied(44, 34, 22, 24),
                    item_bg: Color32::from_rgb(239, 232, 219), item_border: Color32::from_rgb(156, 147, 132),
                    item_sel_bg: Color32::from_rgb(224, 215, 199), item_sel_border: ink,
                    btn_idle: Color32::from_rgb(230, 222, 207), btn_idle_text: ink, edit_hl: ink,
                    text_primary: ink, text_secondary: Color32::from_rgb(76, 70, 62),
                    text_muted: Color32::from_rgb(96, 88, 77),
                    accent, accent_soft: Color32::from_rgb(224, 215, 199), on_accent,
                    success: Color32::from_rgb(14, 124, 78), warning: Color32::from_rgb(168, 98, 8),
                    danger: Color32::from_rgb(185, 28, 28), info: Color32::from_rgb(37, 99, 200),
                }
            }
            ThemeMode::WarmLight => {
                let paper = Color32::from_rgb(247, 241, 230); // #F7F1E6
                let ink = Color32::from_rgb(31, 29, 26);
                let sel_bg = blend_color(paper, accent, 0.12);
                Self {
                    mode, ui_style, edit_mode: false, is_oled: false, is_light: true,
                    bg_canvas: Color32::from_rgb(235, 228, 214), bg_panel: Color32::from_rgb(235, 228, 214),
                    bg_card: paper, bg_recessed: Color32::from_rgb(239, 232, 218),
                    bg_hover: Color32::from_rgb(235, 226, 210), bg_active: sel_bg,
                    border: Color32::from_rgb(214, 205, 190), border_strong: Color32::from_rgb(156, 147, 132),
                    card_top_hl: Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                    shadow_color: Color32::from_rgba_unmultiplied(44, 34, 22, 16),
                    item_bg: Color32::from_rgb(243, 237, 225), item_border: Color32::from_rgb(216, 208, 193),
                    item_sel_bg: sel_bg, item_sel_border: accent,
                    btn_idle: Color32::from_rgb(235, 228, 214), btn_idle_text: ink, edit_hl: ink,
                    text_primary: ink, text_secondary: Color32::from_rgb(76, 70, 62),
                    text_muted: Color32::from_rgb(108, 100, 88),
                    accent, accent_soft: sel_bg, on_accent,
                    success: Color32::from_rgb(14, 124, 78), warning: Color32::from_rgb(168, 98, 8),
                    danger: Color32::from_rgb(185, 28, 28), info: Color32::from_rgb(37, 99, 200),
                }
            }
        }
    }
}

pub fn apply_palette_to_ctx(ctx: &egui::Context, pal: &Palette) {
    let base_theme = if pal.is_light { Theme::Light } else { Theme::Dark };
    let mut visuals = if pal.is_light { Visuals::light() } else { Visuals::dark() };
    let active_accent = if pal.edit_mode { pal.edit_hl } else { pal.accent };
    let active_text = contrast_text_on(active_accent);

    visuals.window_fill = pal.bg_canvas;
    visuals.panel_fill = pal.bg_canvas;
    visuals.faint_bg_color = pal.bg_card;
    visuals.extreme_bg_color = pal.bg_recessed;
    visuals.code_bg_color = pal.bg_recessed;
    visuals.override_text_color = None;
    visuals.hyperlink_color = active_accent;

    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    let idle_txt = contrast_text_on(pal.btn_idle);
    let quiet_stroke = if pal.is_oled { pal.item_border } else { blend_color(pal.btn_idle, pal.item_border, 0.72) };
    visuals.widgets.inactive.bg_fill = pal.btn_idle;
    visuals.widgets.inactive.weak_bg_fill = pal.btn_idle;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, quiet_stroke);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, idle_txt);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    let hov_bg = if pal.is_oled { Color32::BLACK } else { blend_color(pal.btn_idle, active_accent, 0.20) };
    let hov_txt = if pal.is_oled { pal.text_primary } else { contrast_text_on(hov_bg) };
    visuals.widgets.hovered.bg_fill = hov_bg;
    visuals.widgets.hovered.weak_bg_fill = hov_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(if pal.is_oled { 1.25 } else { 1.0 }, active_accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, hov_txt);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    if pal.is_oled {
        visuals.widgets.active.bg_fill = Color32::BLACK;
        visuals.widgets.active.weak_bg_fill = Color32::BLACK;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, active_accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, active_accent);
    } else {
        visuals.widgets.active.bg_fill = active_accent;
        visuals.widgets.active.weak_bg_fill = active_accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, active_accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, active_text);
    }
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    let open_bg = if pal.is_oled { Color32::BLACK } else { blend_color(pal.btn_idle, active_accent, 0.16) };
    let open_txt = if pal.is_oled { pal.text_primary } else { contrast_text_on(open_bg) };
    visuals.widgets.open.bg_fill = open_bg;
    visuals.widgets.open.weak_bg_fill = open_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, active_accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, open_txt);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = active_accent;
    visuals.selection.stroke = Stroke::new(1.0, active_text);
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.popup_shadow = if pal.is_oled {
        Shadow::NONE
    } else {
        Shadow { offset: [0, 4], blur: 14, spread: 0, color: pal.shadow_color }
    };

    let mut style = egui::Style { visuals, ..egui::Style::default() };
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

    ctx.set_theme(base_theme);
    ctx.set_style_of(base_theme, style);
}