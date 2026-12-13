//! MODULE: src/lib.rs
//! OWNS: Public crate root, module exports, and Tier-3 Personal `AppPatch` contract.
//! DEPENDS_ON: app, config, gguf, plan, platform, runtime, schema, ui, workers
//! INVARIANTS: Zero personal paths/IPs/hardware in public crate; version comes from CARGO_PKG_VERSION.
//! TESTS: tests/arch_guards.rs

pub mod app;
pub mod config;
pub mod gguf;
pub mod plan;
pub mod platform;
pub mod runtime;
pub mod schema;
pub mod ui;
pub mod workers;

use config::AppConfig;
use plan::LaunchAdapterFn;

/// Overlay hook allowing a private crate (Tier 3: Personal) to inject defaults,
/// branding, hardware hints, embedded fallback help.md, custom icon bytes, and launch adapters
/// without putting any personal data into the public Core / Plus repository.
#[derive(Clone, Default)]
pub struct AppPatch {
    pub app_title: Option<String>,
    pub version_label: Option<String>,
    pub hardware_hint_label: Option<String>,
    pub default_rpc_endpoint: Option<String>,
    pub default_config_fn: Option<fn() -> AppConfig>,
    pub post_load_fn: Option<fn(&mut AppConfig)>,
    pub embedded_help_md: Option<&'static str>,
    pub embedded_icon_bytes: Option<&'static [u8]>,
    pub launch_adapter_fn: Option<LaunchAdapterFn>,
}

impl AppPatch {
    pub fn tier_name(&self) -> &'static str {
        if self.default_config_fn.is_some()
            || self.embedded_icon_bytes.is_some()
            || self.embedded_help_md.is_some()
        {
            "Personal"
        } else if cfg!(feature = "plus") {
            "Plus"
        } else {
            "Core"
        }
    }

    pub fn effective_version(&self) -> &str {
        self.version_label
            .as_deref()
            .unwrap_or(concat!("v", env!("CARGO_PKG_VERSION")))
    }

    pub fn effective_hardware_label(&self) -> &str {
        self.hardware_hint_label
            .as_deref()
            .unwrap_or("GPU VRAM + System RAM")
    }

    pub fn effective_rpc_default(&self) -> &str {
        self.default_rpc_endpoint
            .as_deref()
            .unwrap_or("127.0.0.1:50052")
    }
}

/// Phase-4B placeholder entrypoint; wired to the `eframe` UI shell in Phase 5.
pub fn run_app(_patch: AppPatch) -> eframe::Result<()> {
    Ok(())
}