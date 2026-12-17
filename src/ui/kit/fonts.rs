//! MODULE: src/ui/kit/fonts.rs
//! OWNS: Bundled Inter Regular/SemiBold and JetBrains Mono Regular/Medium font registration.
//! DEPENDS_ON: eframe::egui, std::sync::Arc
//! INVARIANTS: Registers InterSemiBold and MonoMedium families identically to v1.9.0.
//! TESTS: tests/ui_kit_tests.rs

use eframe::egui;
use std::sync::Arc;

pub fn semibold_family() -> egui::FontFamily {
    egui::FontFamily::Name("InterSemiBold".into())
}

pub fn install_bundled_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "inter_regular".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "inter_semibold".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jbmono_regular".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jbmono_medium".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/JetBrainsMono-Medium.ttf"
        ))),
    );

    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "inter_regular".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "jbmono_regular".to_owned());
    }

    fonts.families.insert(
        semibold_family(),
        vec!["inter_semibold".to_owned(), "inter_regular".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name("MonoMedium".into()),
        vec!["jbmono_medium".to_owned(), "jbmono_regular".to_owned()],
    );

    ctx.set_fonts(fonts);
}