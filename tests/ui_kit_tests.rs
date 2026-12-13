use ai_control_center::config::ThemeMode;
use ai_control_center::ui::kit::{
    Palette, contrast_text_on, decode_icon_bytes, matches_filter, rgb_to_color32,
};
use eframe::egui::Color32;
use std::io::Cursor;

#[test]
fn oled_black_palette_stays_pure_black_with_distinct_accents() {
    let oled = Palette::for_theme(ThemeMode::OledBlack, [56, 189, 248]);
    assert_eq!(oled.bg_canvas, Color32::BLACK);
    assert_eq!(oled.bg_panel, Color32::BLACK);
    assert!(!oled.is_light);
    assert_eq!(oled.accent, rgb_to_color32([56, 189, 248]));

    let light = Palette::for_theme(ThemeMode::WarmLight, [29, 78, 216]);
    assert!(light.is_light);
    assert_ne!(light.bg_canvas, Color32::BLACK);
    assert_eq!(light.on_accent, Color32::WHITE);

    // High-luminance accent gets dark foreground text for readability
    assert_ne!(contrast_text_on(Color32::from_rgb(250, 230, 80)), Color32::WHITE);
    assert_eq!(contrast_text_on(Color32::from_rgb(20, 40, 120)), Color32::WHITE);
}

#[test]
fn filter_matcher_handles_empty_and_case_insensitive_queries() {
    assert!(matches_filter("", &["Flash Attention"]));
    assert!(matches_filter("  kv ", &["Cache Type", "KV Key Type (-ctk)"]));
    assert!(!matches_filter("turboquant", &["Flash Attention", "-fa"]));
}

#[test]
fn decode_icon_bytes_decodes_valid_png_and_rejects_corrupt_data() {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([56, 189, 248, 255]));
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .expect("encode png");

    let icon = decode_icon_bytes(&png_bytes).expect("decode icon");
    assert_eq!(icon.width, 4);
    assert_eq!(icon.height, 4);
    assert_eq!(icon.rgba.len(), 4 * 4 * 4);

    assert!(decode_icon_bytes(b"not-a-valid-image").is_none());
}
#[test]
fn classic_19_oled_keeps_all_surfaces_pure_black() {
    use ai_control_center::config::{ThemeMode, UiStyle};
    use ai_control_center::ui::kit::Palette;
    use eframe::egui::Color32;

    for edit in [false, true] {
        let p = Palette::for_style(ThemeMode::OledBlack, [139, 92, 246], UiStyle::Classic19, edit);
        assert_eq!(p.bg_canvas, Color32::BLACK);
        assert_eq!(p.bg_panel, Color32::BLACK);
        assert_eq!(p.bg_card, Color32::BLACK);
        assert_eq!(p.bg_recessed, Color32::BLACK);
        assert_eq!(p.bg_hover, Color32::BLACK);
        assert_eq!(p.bg_active, Color32::BLACK);
    }
}
