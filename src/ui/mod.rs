//! MODULE: src/ui/mod.rs
//! OWNS: User interface layer exports (`kit`, `views`, `shell`, `tray`, `run_app`).
//! DEPENDS_ON: ui::{kit, shell, tray, views}
//! INVARIANTS: Thin pure view layer; state mutations flow strictly through `AppAction`.
//! TESTS: tests/ui_kit_tests.rs

pub mod kit;
mod shell;
mod tray;
pub mod views;

pub use shell::run_app;