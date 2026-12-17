//! MODULE: src/ui/views/mod.rs
//! OWNS: Pure workspace view exports (header, nav, sidebar, deck, inspector, drawer, consoles, setup, status).
//! DEPENDS_ON: ui::views::{appearance, consoles, deck, drawer, header, header_telemetry, inspector, inspector_core, inspector_schema, nav, setup_engines, setup_lan, setup_paths, sidebar, sidebar_ops, status_bar}
//! INVARIANTS: Every view stays <= 350 lines and emits side effects via `Vec<AppAction>`.
//! TESTS: tests/arch_guards.rs

mod appearance;
mod consoles;
mod deck;
mod deck_edit;
mod drawer;
mod header;
mod header_telemetry;
mod inspector;
mod inspector_core;
mod inspector_schema;
mod nav;
mod setup_engines;
mod setup_lan;
mod setup_paths;
mod sidebar;
mod sidebar_ops;
mod status_bar;

pub use appearance::draw_appearance;
pub use consoles::{draw_bottom_error_log, draw_floating_consoles};
pub use deck::draw_routing_deck;
pub use drawer::draw_right_drawer;
pub use header::draw_header;
pub use inspector::draw_inspector;
pub use nav::draw_nav_drawer;
pub use setup_engines::draw_setup_engines;
pub use setup_lan::draw_setup_lan;
pub use setup_paths::draw_setup_paths;
pub use sidebar::draw_sidebar;
pub use status_bar::draw_status_bar;