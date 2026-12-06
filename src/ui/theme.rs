use crate::config::{EnginePreset, ThemeMode};
use crate::runtime;
use eframe::egui;

#[derive(Clone, Copy)]
pub(crate) struct UiPalette {
    pub canvas: egui::Color32,
    pub card_bg: egui::Color32,
    pub card_border: egui::Color32,
    pub card_top_hl: egui::Color32,
    pub well_bg: egui::Color32,
    pub row_hover: egui::Color32,
    pub shadow_color: egui::Color32,
    pub item_bg: egui::Color32,
    pub item_border: egui::Color32,
    pub item_sel_bg: egui::Color32,
    pub item_sel_border: egui::Color32,
    pub code_bg: egui::Color32,
    pub text: egui::Color32,
    pub muted: egui::Color32,
    pub accent: egui::Color32,
    pub accent_text: egui::Color32,
    pub btn_idle: egui::Color32,
    pub btn_idle_text: egui::Color32,
    pub edit_hl: egui::Color32,
    pub is_oled: bool,
    pub is_light: bool,
}

pub(crate) const ENGINE_COLOR_PALETTE: [[u8; 3]; 8] = [
    [59, 130, 246],  // Blue
    [234, 120, 48],  // Orange
    [16, 185, 129],  // Emerald
    [168, 85, 247],  // Purple
    [6, 182, 212],   // Cyan
    [244, 63, 94],   // Rose
    [234, 179, 8],   // Gold
    [129, 140, 248], // Indigo
];

pub(crate) fn contrast_on(c: egui::Color32) -> egui::Color32 {
    let luma = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if luma > 155.0 {
        egui::Color32::from_rgb(24, 22, 19)
    } else {
        egui::Color32::WHITE
    }
}

pub(crate) fn blend_color(base: egui::Color32, tint: egui::Color32, factor: f32) -> egui::Color32 {
    let f = factor.clamp(0.0, 1.0);
    let r = (base.r() as f32 * (1.0 - f) + tint.r() as f32 * f).round() as u8;
    let g = (base.g() as f32 * (1.0 - f) + tint.g() as f32 * f).round() as u8;
    let b = (base.b() as f32 * (1.0 - f) + tint.b() as f32 * f).round() as u8;
    egui::Color32::from_rgb(r, g, b)
}

pub(crate) fn palette_for(mode: ThemeMode, accent_rgb: [u8; 3], edit_mode: bool) -> UiPalette {
    let accent = egui::Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
    let accent_text = contrast_on(accent);
    let w = egui::Color32::WHITE;
    match mode {
        // Pure OLED Black: EVERY surface stays #000000; only theme-controlled boundary outlines define hierarchy.
        ThemeMode::OledBlack if edit_mode => UiPalette {
            canvas: egui::Color32::BLACK,
            card_bg: egui::Color32::BLACK,
            card_border: w,
            card_top_hl: w,
            well_bg: egui::Color32::BLACK,
            row_hover: egui::Color32::BLACK,
            shadow_color: egui::Color32::TRANSPARENT,
            item_bg: egui::Color32::BLACK,
            item_border: egui::Color32::from_rgb(140, 144, 156),
            item_sel_bg: egui::Color32::BLACK,
            item_sel_border: w,
            code_bg: egui::Color32::BLACK,
            text: w,
            muted: egui::Color32::from_rgb(186, 190, 202),
            accent,
            accent_text,
            btn_idle: egui::Color32::BLACK,
            btn_idle_text: w,
            edit_hl: w,
            is_oled: true,
            is_light: false,
        },
        ThemeMode::OledBlack => {
            let oled_card_outline = blend_color(egui::Color32::from_rgb(30, 34, 44), accent, 0.12);
            let oled_item_outline = blend_color(egui::Color32::from_rgb(38, 43, 54), accent, 0.08);
            UiPalette {
                canvas: egui::Color32::BLACK,
                card_bg: egui::Color32::BLACK,
                card_border: oled_card_outline,
                card_top_hl: blend_color(oled_card_outline, accent, 0.20),
                well_bg: egui::Color32::BLACK,
                row_hover: egui::Color32::BLACK,
                shadow_color: egui::Color32::TRANSPARENT,
                item_bg: egui::Color32::BLACK,
                item_border: oled_item_outline,
                item_sel_bg: egui::Color32::BLACK,
                item_sel_border: accent,
                code_bg: egui::Color32::BLACK,
                text: egui::Color32::from_rgb(242, 244, 248),
                muted: egui::Color32::from_rgb(142, 150, 166),
                accent,
                accent_text,
                btn_idle: egui::Color32::BLACK,
                btn_idle_text: egui::Color32::from_rgb(234, 238, 246),
                edit_hl: w,
                is_oled: true,
                is_light: false,
            }
        }
        ThemeMode::Grey if edit_mode => UiPalette {
            canvas: egui::Color32::from_rgb(20, 22, 26),
            card_bg: egui::Color32::from_rgb(31, 34, 40),
            card_border: w,
            card_top_hl: egui::Color32::from_rgb(190, 196, 210),
            well_bg: egui::Color32::from_rgb(16, 18, 22),
            row_hover: egui::Color32::from_rgb(42, 46, 55),
            shadow_color: egui::Color32::from_black_alpha(72),
            item_bg: egui::Color32::from_rgb(38, 42, 50),
            item_border: egui::Color32::from_rgb(140, 145, 158),
            item_sel_bg: egui::Color32::from_rgb(56, 61, 72),
            item_sel_border: w,
            code_bg: egui::Color32::from_rgb(16, 18, 22),
            text: w,
            muted: egui::Color32::from_rgb(192, 196, 208),
            accent,
            accent_text,
            btn_idle: egui::Color32::from_rgb(44, 48, 57),
            btn_idle_text: w,
            edit_hl: w,
            is_oled: false,
            is_light: false,
        },
        ThemeMode::Grey => UiPalette {
            canvas: egui::Color32::from_rgb(19, 21, 26),
            card_bg: egui::Color32::from_rgb(27, 30, 37),
            card_border: egui::Color32::from_rgb(43, 48, 60),
            card_top_hl: egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            well_bg: egui::Color32::from_rgb(21, 23, 29),
            row_hover: egui::Color32::from_rgb(36, 40, 50),
            shadow_color: egui::Color32::from_black_alpha(58),
            item_bg: egui::Color32::from_rgb(32, 36, 45),
            item_border: egui::Color32::from_rgb(48, 54, 66),
            item_sel_bg: blend_color(egui::Color32::from_rgb(32, 36, 45), accent, 0.18),
            item_sel_border: accent,
            code_bg: egui::Color32::from_rgb(16, 18, 23),
            text: egui::Color32::from_rgb(242, 244, 248),
            muted: egui::Color32::from_rgb(148, 156, 174),
            accent,
            accent_text,
            btn_idle: egui::Color32::from_rgb(38, 42, 52),
            btn_idle_text: egui::Color32::from_rgb(236, 240, 248),
            edit_hl: w,
            is_oled: false,
            is_light: false,
        },
        // Warm Matte Light anchored on #F7F1E6 (247, 241, 230)
        ThemeMode::Light if edit_mode => {
            let ink = egui::Color32::from_rgb(32, 28, 24);
            UiPalette {
                canvas: egui::Color32::from_rgb(237, 229, 215),
                card_bg: egui::Color32::from_rgb(247, 241, 230),
                card_border: ink,
                card_top_hl: egui::Color32::from_rgb(255, 251, 242),
                well_bg: egui::Color32::from_rgb(230, 222, 201),
                row_hover: egui::Color32::from_rgb(236, 227, 211),
                shadow_color: egui::Color32::from_rgba_unmultiplied(44, 34, 22, 24),
                item_bg: egui::Color32::from_rgb(239, 232, 219),
                item_border: egui::Color32::from_rgb(156, 147, 132),
                item_sel_bg: egui::Color32::from_rgb(224, 215, 199),
                item_sel_border: ink,
                code_bg: egui::Color32::from_rgb(230, 222, 201),
                text: ink,
                muted: egui::Color32::from_rgb(96, 88, 77),
                accent,
                accent_text,
                btn_idle: egui::Color32::from_rgb(230, 222, 207),
                btn_idle_text: ink,
                edit_hl: ink,
                is_oled: false,
                is_light: true,
            }
        }
        ThemeMode::Light => {
            let paper = egui::Color32::from_rgb(247, 241, 230); // #F7F1E6
            let ink = egui::Color32::from_rgb(31, 29, 26);
            UiPalette {
                canvas: egui::Color32::from_rgb(235, 228, 214),
                card_bg: paper,
                card_border: egui::Color32::from_rgb(214, 205, 190),
                card_top_hl: egui::Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                well_bg: egui::Color32::from_rgb(239, 232, 218),
                row_hover: egui::Color32::from_rgb(235, 226, 210),
                shadow_color: egui::Color32::from_rgba_unmultiplied(44, 34, 22, 16),
                item_bg: egui::Color32::from_rgb(243, 237, 225),
                item_border: egui::Color32::from_rgb(216, 208, 193),
                item_sel_bg: blend_color(paper, accent, 0.12),
                item_sel_border: accent,
                code_bg: egui::Color32::from_rgb(234, 226, 211),
                text: ink,
                muted: egui::Color32::from_rgb(108, 100, 88),
                accent,
                accent_text,
                btn_idle: egui::Color32::from_rgb(235, 228, 214),
                btn_idle_text: ink,
                edit_hl: ink,
                is_oled: false,
                is_light: true,
            }
        }
    }
}

pub(crate) fn default_engine_rgb(label_or_tag: &str) -> [u8; 3] {
    let low = label_or_tag.trim().to_ascii_lowercase();
    if low.is_empty() || low.contains("llama") || low.contains("global") {
        return ENGINE_COLOR_PALETTE[0];
    }
    if low.contains("rusting") {
        return ENGINE_COLOR_PALETTE[1];
    }
    if low.contains("turbo") {
        return ENGINE_COLOR_PALETTE[2];
    }
    let hash = low
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    ENGINE_COLOR_PALETTE[1 + (hash % (ENGINE_COLOR_PALETTE.len() - 1))]
}

pub(crate) fn engine_badge_color_for(
    label_or_tag: &str,
    saved_engines: &[EnginePreset],
) -> egui::Color32 {
    let trimmed = label_or_tag.trim();
    if !trimmed.is_empty() {
        let low = trimmed.to_ascii_lowercase();
        if let Some(eng) = saved_engines
            .iter()
            .find(|e| e.label.trim().eq_ignore_ascii_case(trimmed))
            .or_else(|| {
                saved_engines.iter().find(|e| {
                    let el = e.label.trim().to_ascii_lowercase();
                    !el.is_empty() && (el.contains(&low) || low.contains(&el))
                })
            })
            && let Some([r, g, b]) = eng.color_rgb {
                return egui::Color32::from_rgb(r, g, b);
            }
    }
    let [r, g, b] = default_engine_rgb(label_or_tag);
    egui::Color32::from_rgb(r, g, b)
}

pub(crate) fn apply_app_theme(
    ctx: &egui::Context,
    mode: ThemeMode,
    accent_rgb: [u8; 3],
    edit_mode: bool,
) {
    let pal = palette_for(mode, accent_rgb, edit_mode);
    let egui_theme = if mode == ThemeMode::Light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(egui_theme);

    let mut visuals = if mode == ThemeMode::Light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    let active_accent = if edit_mode { pal.edit_hl } else { pal.accent };
    let active_text = contrast_on(active_accent);

    visuals.window_fill = pal.canvas;
    visuals.panel_fill = pal.canvas;
    visuals.faint_bg_color = pal.card_bg;
    visuals.extreme_bg_color = pal.code_bg;
    visuals.code_bg_color = pal.code_bg;
    visuals.override_text_color = None;
    visuals.hyperlink_color = active_accent;

    visuals.widgets.noninteractive.bg_fill = pal.card_bg;
    visuals.widgets.noninteractive.weak_bg_fill = pal.card_bg;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.card_border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, pal.text);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(8);

    let idle_txt = contrast_on(pal.btn_idle);
    let quiet_stroke = if pal.is_oled {
        pal.item_border
    } else {
        blend_color(pal.btn_idle, pal.item_border, 0.72)
    };
    visuals.widgets.inactive.bg_fill = pal.btn_idle;
    visuals.widgets.inactive.weak_bg_fill = pal.btn_idle;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, quiet_stroke);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, idle_txt);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

    let hovered_bg = if pal.is_oled {
        egui::Color32::BLACK
    } else {
        blend_color(pal.btn_idle, active_accent, 0.20)
    };
    let hovered_txt = if pal.is_oled {
        pal.text
    } else {
        contrast_on(hovered_bg)
    };
    visuals.widgets.hovered.bg_fill = hovered_bg;
    visuals.widgets.hovered.weak_bg_fill = hovered_bg;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(if pal.is_oled { 1.25 } else { 1.0 }, active_accent);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, hovered_txt);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

    if pal.is_oled {
        visuals.widgets.active.bg_fill = egui::Color32::BLACK;
        visuals.widgets.active.weak_bg_fill = egui::Color32::BLACK;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.5, active_accent);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, active_accent);
    } else {
        visuals.widgets.active.bg_fill = active_accent;
        visuals.widgets.active.weak_bg_fill = active_accent;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, active_accent);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, active_text);
    }
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);

    let open_bg = if pal.is_oled {
        egui::Color32::BLACK
    } else {
        blend_color(pal.btn_idle, active_accent, 0.16)
    };
    let open_txt = if pal.is_oled {
        pal.text
    } else {
        contrast_on(open_bg)
    };
    visuals.widgets.open.bg_fill = open_bg;
    visuals.widgets.open.weak_bg_fill = open_bg;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, active_accent);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, open_txt);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(6);

    visuals.selection.bg_fill = active_accent;
    visuals.selection.stroke = egui::Stroke::new(1.0, active_text);
    visuals.window_stroke = egui::Stroke::new(1.0, pal.card_border);
    visuals.window_corner_radius = egui::CornerRadius::same(10);
    visuals.popup_shadow = if pal.is_oled {
        egui::Shadow::NONE
    } else {
        egui::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: pal.shadow_color,
        }
    };

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style_of(egui_theme)).clone();
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::proportional(14.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::proportional(11.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::proportional(11.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::monospace(10.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::proportional(9.5),
    );
    style.spacing.item_spacing = egui::vec2(6.0, 3.5);
    style.spacing.button_padding = egui::vec2(8.0, 2.5);
    style.spacing.interact_size.y = 20.0;
    style.spacing.window_margin = egui::Margin::same(8);
    let mut scroll = egui::style::ScrollStyle::floating();
    scroll.bar_width = 5.0;
    scroll.floating_width = 3.5;
    style.spacing.scroll = scroll;
    ctx.set_style_of(egui_theme, style);
}

pub(crate) fn themed_card(pal: UiPalette) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, pal.card_border))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
}

pub(crate) fn pill_switch(
    ui: &mut egui::Ui,
    value: &mut bool,
    on_text: &str,
    off_text: &str,
    edit_mode: bool,
    pal: UiPalette,
    tip: &str,
) -> bool {
    let label = if *value { on_text } else { off_text };
    let on_col = if edit_mode {
        pal.edit_hl
    } else {
        egui::Color32::from_rgb(16, 185, 129)
    };
    let font = egui::FontId::new(10.5, super::fonts::semibold_family());
    let g_on = ui
        .painter()
        .layout_no_wrap(on_text.to_string(), font.clone(), pal.text);
    let g_off = ui
        .painter()
        .layout_no_wrap(off_text.to_string(), font.clone(), pal.muted);
    let txt_w = g_on.size().x.max(g_off.size().x);
    let total_w = txt_w + 46.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, 21.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let outer_fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if *value {
            blend_color(pal.card_bg, on_col, 0.13)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };
        let outer_border = if *value {
            if pal.is_oled {
                on_col
            } else {
                blend_color(pal.item_border, on_col, 0.60)
            }
        } else if hovered {
            pal.accent
        } else {
            pal.item_border
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(10), outer_fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(10),
            egui::Stroke::new(if *value && pal.is_oled { 1.15 } else { 1.0 }, outer_border),
            egui::StrokeKind::Inside,
        );

        let txt_col = if *value {
            if pal.is_oled { on_col } else { pal.text }
        } else if hovered {
            pal.text
        } else {
            pal.muted
        };
        let g = ui.painter().layout_no_wrap(label.to_string(), font, txt_col);
        ui.painter().galley(
            egui::pos2(rect.left() + 9.0, rect.center().y - g.size().y * 0.5),
            g,
            txt_col,
        );

        let cap_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0, rect.center().y),
            egui::vec2(26.0, 14.0),
        );
        super::widgets::paint_capsule_switch(ui, cap_rect, resp.id, pal, *value, on_col, hovered);
    }

    let resp = if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    };
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
}

pub(crate) fn plain_help_row(
    ui: &mut egui::Ui,
    show_hints: bool,
    pal: UiPalette,
    tags: &[(&str, egui::Color32)],
    text: &str,
) {
    if !show_hints {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (tag, col) in tags {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("[{tag}]"))
                        .size(10.5)
                        .strong()
                        .color(*col),
                )
                .selectable(false),
            );
        }
        ui.add(
            egui::Label::new(egui::RichText::new(text).size(11.0).color(pal.muted))
                .selectable(false),
        );
    });
}

pub(crate) fn pasteable_singleline(
    ui: &mut egui::Ui,
    value: &mut String,
    width: f32,
    hint: &str,
) -> egui::Response {
    let mut edit = egui::TextEdit::singleline(value).desired_width(width);
    if !hint.is_empty() {
        edit = edit.hint_text(hint);
    }
    let resp = ui.add(edit);
    if resp.has_focus() {
        let (paste_pressed, copy_pressed, had_native_paste) = ui.ctx().input(|i| {
            let mod_key = i.modifiers.ctrl || i.modifiers.command;
            let paste = mod_key && i.key_pressed(egui::Key::V);
            let copy = mod_key && i.key_pressed(egui::Key::C);
            let native_p = i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
            (paste, copy, native_p)
        });
        if paste_pressed && !had_native_paste
            && let Some(clip) = runtime::read_from_clipboard() {
                let cleaned = clip.replace(['\r', '\n'], " ");
                let trimmed = cleaned.trim();
                if !trimmed.is_empty() {
                    if !value.is_empty() && !value.ends_with(' ') && !value.ends_with('\\') {
                        value.push(' ');
                    }
                    value.push_str(trimmed);
                }
            }
        if copy_pressed && !value.is_empty() {
            let _ = runtime::copy_to_clipboard(value);
        }
    }
    resp
}

pub(crate) fn valid_dialog_dir(dir: &str) -> Option<&std::path::Path> {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let p = std::path::Path::new(trimmed);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

pub(crate) fn file_dialog_in(dir: &str) -> rfd::FileDialog {
    let mut dlg = rfd::FileDialog::new();
    if let Some(p) = valid_dialog_dir(dir) {
        dlg = dlg.set_directory(p);
    }
    dlg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oled_black_keeps_all_surfaces_pure_black() {
        for edit in [false, true] {
            let p = palette_for(ThemeMode::OledBlack, [59, 130, 246], edit);
            assert!(p.is_oled);
            assert_eq!(p.canvas, egui::Color32::BLACK);
            assert_eq!(p.card_bg, egui::Color32::BLACK);
            assert_eq!(p.well_bg, egui::Color32::BLACK);
            assert_eq!(p.row_hover, egui::Color32::BLACK);
            assert_eq!(p.item_bg, egui::Color32::BLACK);
            assert_eq!(p.item_sel_bg, egui::Color32::BLACK);
            assert_eq!(p.code_bg, egui::Color32::BLACK);
            assert_eq!(p.btn_idle, egui::Color32::BLACK);
            assert_ne!(p.card_border, egui::Color32::BLACK);
        }
    }

    #[test]
    fn dark_grey_and_light_have_distinct_elevation_layers() {
        let g = palette_for(ThemeMode::Grey, [59, 130, 246], false);
        assert!(!g.is_oled && !g.is_light);
        assert_ne!(g.canvas, g.card_bg);
        assert_ne!(g.card_bg, g.well_bg);

        let l = palette_for(ThemeMode::Light, [59, 130, 246], false);
        assert!(!l.is_oled && l.is_light);
        assert_ne!(l.canvas, l.card_bg);
        assert_ne!(l.card_bg, l.well_bg);
    }
}