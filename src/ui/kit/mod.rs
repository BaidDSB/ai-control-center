//! MODULE: src/ui/kit/mod.rs
//! OWNS: Stateless tactile native vector widget library exports (`fonts`, `theme`, `dialogs`, `cards`, `controls`, `rows`, `telemetry`).
//! DEPENDS_ON: ui::kit::{cards, controls, dialogs, fonts, rows, telemetry, theme}
//! INVARIANTS: Pure rendering primitives with zero AppState mutation or background thread spawning.
//! TESTS: tests/ui_kit_tests.rs

mod cards;
mod controls;
mod dialogs;
mod fonts;
mod rows;
mod telemetry;
mod theme;

pub use cards::{
    accordion_header, elevated_card_frame, pill_badge, recessed_card_frame, section_disclosure,
    status_dot_pill, strip_card_frame,
};
pub use controls::{
    ChipSpec, MiniIcon, capsule_switch, hero_button, linked_model_chip, mini_icon_button,
    segmented_control, strip_button,
};
pub use dialogs::{
    decode_icon_bytes, load_window_icon, pick_exe_file, pick_folder, pick_json_file,
    pick_model_file, pick_script_file, pick_toml_file, save_toml_file,
};
pub use fonts::install_bundled_fonts;
pub use rows::{matches_filter, path_picker_row, property_row, search_input_box};
pub use telemetry::{
    TelemetryMeterSpec, mini_sparkline, speed_readout_pill, telemetry_meter_bar, vram_budget_bar,
};
pub use theme::{
    ACCENT_SWATCHES, Palette, apply_palette_to_ctx, contrast_text_on, rgb_to_color32,
};