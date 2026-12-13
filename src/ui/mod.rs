//! MODULE: src/ui/mod.rs
//! OWNS: Top-level egui/eframe UI module exports (stateless kit, pure workspace views & app shell).
//! DEPENDS_ON: ui::{kit, shell, views}
//! INVARIANTS: Views never mutate backend/runtime directly; all side effects go through AppAction.
//! TESTS: tests/ui_kit_tests.rs

pub mod kit;
pub mod shell;
pub mod views;

pub use shell::run_app;