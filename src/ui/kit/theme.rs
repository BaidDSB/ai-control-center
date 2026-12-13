//! MODULE: src/ui/kit/theme.rs
//! OWNS: OLED Black (#000000), Dark Grey, and Warm Matte Light palettes + egui 0.37 Visuals sync.
//! DEPENDS_ON: config::ThemeMode, eframe::egui
//! INVARIANTS: OLED Black canvas stays pure #000000 with crisp 1px outlines and zero grey surface wash.
//! TESTS: tests/ui_kit_tests.rs

use crate::config::ThemeMode;
use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke, Theme, Visuals};

/// Curated accent swatches offered in the Appearance settings page.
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

/// Complete semantic color tokens derived from `ThemeMode` + per-theme accent RGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub mode: ThemeMode,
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

/// Converts a `[r, g, b]` array into an opaque `egui::Color32`.
pub fn rgb_to_color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Returns crisp dark or white text color depending on perceptual luminance of `bg`.
pub fn contrast_text_on(bg: Color32) -> Color32 {
    let lum = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
    if lum > 152.0 {
        Color32::from_rgb(12, 14, 18)
    } else {
        Color32::WHITE
    }
}

impl Palette {
    /// Builds the semantic palette for `mode` and its saved per-theme `accent_rgb`.
    pub fn for_theme(mode: ThemeMode, accent_rgb: [u8; 3]) -> Self {
        let accent = rgb_to_color32(accent_rgb);
        let on_accent = contrast_text_on(accent);

        match mode {
            ThemeMode::OledBlack => Self {
                mode,
                is_light: false,
                bg_canvas: Color32::BLACK,
                bg_panel: Color32::BLACK,
                bg_card: Color32::from_rgb(9, 10, 13),
                bg_recessed: Color32::from_rgb(4, 5, 7),
                bg_hover: Color32::from_rgb(20, 22, 27),
                bg_active: Color32::from_rgb(28, 31, 38),
                border: Color32::from_rgb(38, 40, 46),
                border_strong: Color32::from_rgb(66, 70, 80),
                text_primary: Color32::from_rgb(242, 244, 248),
                text_secondary: Color32::from_rgb(176, 182, 194),
                text_muted: Color32::from_rgb(116, 122, 134),
                accent,
                accent_soft: accent.gamma_multiply(0.18),
                on_accent,
                success: Color32::from_rgb(34, 197, 94),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                info: Color32::from_rgb(56, 189, 248),
            },
            ThemeMode::DarkGrey => Self {
                mode,
                is_light: false,
                bg_canvas: Color32::from_rgb(22, 24, 29),
                bg_panel: Color32::from_rgb(27, 30, 36),
                bg_card: Color32::from_rgb(34, 38, 46),
                bg_recessed: Color32::from_rgb(18, 20, 25),
                bg_hover: Color32::from_rgb(44, 49, 59),
                bg_active: Color32::from_rgb(53, 59, 71),
                border: Color32::from_rgb(56, 62, 74),
                border_strong: Color32::from_rgb(84, 92, 108),
                text_primary: Color32::from_rgb(238, 241, 246),
                text_secondary: Color32::from_rgb(174, 182, 196),
                text_muted: Color32::from_rgb(122, 130, 145),
                accent,
                accent_soft: accent.gamma_multiply(0.20),
                on_accent,
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                info: Color32::from_rgb(96, 165, 250),
            },
            ThemeMode::WarmLight => Self {
                mode,
                is_light: true,
                bg_canvas: Color32::from_rgb(244, 241, 234),
                bg_panel: Color32::from_rgb(238, 234, 226),
                bg_card: Color32::from_rgb(251, 249, 244),
                bg_recessed: Color32::from_rgb(229, 224, 214),
                bg_hover: Color32::from_rgb(222, 216, 205),
                bg_active: Color32::from_rgb(212, 206, 194),
                border: Color32::from_rgb(198, 191, 179),
                border_strong: Color32::from_rgb(156, 148, 136),
                text_primary: Color32::from_rgb(26, 25, 23),
                text_secondary: Color32::from_rgb(76, 73, 67),
                text_muted: Color32::from_rgb(120, 115, 106),
                accent,
                accent_soft: accent.gamma_multiply(0.16),
                on_accent,
                success: Color32::from_rgb(21, 128, 61),
                warning: Color32::from_rgb(180, 83, 9),
                danger: Color32::from_rgb(185, 28, 28),
                info: Color32::from_rgb(29, 78, 216),
            },
        }
    }
}

/// Applies `pal` to `ctx` using `egui 0.37` `set_theme` + `set_visuals_of` (syncs OS title bar).
pub fn apply_palette_to_ctx(ctx: &egui::Context, pal: &Palette) {
    let base_theme = if pal.is_light {
        Theme::Light
    } else {
        Theme::Dark
    };
    let mut visuals = if pal.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = pal.bg_canvas;
    visuals.window_fill = pal.bg_card;
    visuals.faint_bg_color = pal.bg_recessed;
    visuals.extreme_bg_color = pal.bg_recessed;
    visuals.code_bg_color = pal.bg_recessed;
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    if pal.mode == ThemeMode::OledBlack {
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
    }

    visuals.override_text_color = Some(pal.text_primary);
    visuals.hyperlink_color = pal.accent;
    visuals.warn_fg_color = pal.warning;
    visuals.error_fg_color = pal.danger;
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, pal.accent);

    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = pal.bg_recessed;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = pal.bg_card;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = pal.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = pal.bg_active;
    visuals.widgets.active.weak_bg_fill = pal.bg_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = pal.bg_hover;
    visuals.widgets.open.weak_bg_fill = pal.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, pal.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    ctx.set_theme(base_theme);
    ctx.set_visuals_of(base_theme, visuals);
}