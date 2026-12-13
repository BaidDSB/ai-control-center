//! MODULE: src/ui/views/mod.rs
//! OWNS: Pure workspace view exports (header strips, nav drawer, sidebar, routing deck, status bar).
//! DEPENDS_ON: ui::views::{deck, header, header_telemetry, nav, sidebar, sidebar_ops, status_bar}
//! INVARIANTS: Every view stays <= 350 lines and emits side effects via `Vec<AppAction>`.
//! TESTS: tests/arch_guards.rs

mod deck;
mod header;
mod header_telemetry;
mod nav;
mod sidebar;
mod sidebar_ops;
mod status_bar;

pub use deck::draw_routing_deck;
pub use header::draw_header;
pub use nav::draw_nav_drawer;
pub use sidebar::draw_sidebar;
pub use status_bar::draw_status_bar;