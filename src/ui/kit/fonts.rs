//! MODULE: src/ui/kit/fonts.rs
//! OWNS: Bundled Inter & JetBrains Mono font registration and desktop typography scale.
//! DEPENDS_ON: eframe::egui, assets/fonts/*.ttf
//! INVARIANTS: Registers bundled TTFs at index 0 so UI typography stays identical on Windows and Linux.
//! TESTS: tests/ui_kit_tests.rs

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
const JBMONO_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");
const JBMONO_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf");

/// Installs bundled Inter + JetBrains Mono fonts and sets balanced desktop text styles.
pub fn install_bundled_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "inter_regular".to_owned(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_semibold".to_owned(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "jbmono_regular".to_owned(),
        Arc::new(FontData::from_static(JBMONO_REGULAR)),
    );
    fonts.font_data.insert(
        "jbmono_medium".to_owned(),
        Arc::new(FontData::from_static(JBMONO_MEDIUM)),
    );

    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "inter_regular".to_owned());
    prop.insert(1, "inter_semibold".to_owned());

    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.insert(0, "jbmono_regular".to_owned());
    mono.insert(1, "jbmono_medium".to_owned());

    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(16.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
    });
}