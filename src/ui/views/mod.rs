//! MODULE: src/ui/views/mod.rs
//! OWNS: Pure workspace view exports (header, nav, sidebar, deck, inspector, drawer, consoles, status).
//! DEPENDS_ON: ui::views::{consoles, deck, drawer, header, header_telemetry, inspector, inspector_core, inspector_schema, nav, sidebar, sidebar_ops, status_bar}
//! INVARIANTS: Every view stays <= 350 lines and emits side effects via `Vec<AppAction>`.
//! TESTS: tests/arch_guards.rs

mod consoles;
mod deck;
mod drawer;
mod header;
mod header_telemetry;
mod inspector;
mod inspector_core;
mod inspector_schema;
mod nav;
mod sidebar;
mod sidebar_ops;
mod status_bar;

pub use consoles::draw_floating_consoles;
pub use deck::draw_routing_deck;
pub use drawer::draw_right_drawer;
pub use header::draw_header;
pub use inspector::draw_inspector;
pub use nav::draw_nav_drawer;
pub use sidebar::draw_sidebar;
pub use status_bar::draw_status_bar;