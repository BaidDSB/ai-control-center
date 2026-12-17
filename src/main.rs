//! MODULE: src/main.rs
//! OWNS: Public Core / Plus binary entrypoint.
//! DEPENDS_ON: ai_control_center
//! INVARIANTS: Must keep windows_subsystem = "windows" in release builds; no business logic here.
//! TESTS: tests/arch_guards.rs

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    let edition = if cfg!(feature = "plus") { "Plus" } else { "Core" };
    let patch = ai_control_center::AppPatch {
        app_title: Some(format!("AI Control Center {edition}")),
        embedded_icon_bytes: Some(include_bytes!("../assets/favicon.ico")),
        ..Default::default()
    };
    ai_control_center::run_app(patch)
}