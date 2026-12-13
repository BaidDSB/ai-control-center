//! MODULE: src/ui/mod.rs
//! OWNS: Top-level egui/eframe UI module exports (stateless kit + Phase 5 views/shell).
//! DEPENDS_ON: ui::kit
//! INVARIANTS: Views never mutate backend/runtime directly; all side effects go through AppAction.
//! TESTS: tests/ui_kit_tests.rs

pub mod kit;