//! MODULE: src/ui/mod.rs
//! OWNS: Top-level egui/eframe UI module exports (stateless kit + pure workspace views).
//! DEPENDS_ON: ui::{kit, views}
//! INVARIANTS: Views never mutate backend/runtime directly; all side effects go through AppAction.
//! TESTS: tests/ui_kit_tests.rs

pub mod kit;
pub mod views;