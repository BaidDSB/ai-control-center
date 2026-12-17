//! MODULE: src/plan/mod.rs
//! OWNS: Unified EnginePlan pipeline (CLI building, two-way sync, RPC guard, diff, YAML & INI).
//! DEPENDS_ON: plan::{cli_builder, diff, manual_sync, router_ini, rpc_guard, simple_args, swap_yaml, tokenize, types}
//! INVARIANTS: Single pipeline serves all 8 engines; zero egui or process-spawning imports here.
//! TESTS: tests/plan_tests.rs

mod cli_builder;
mod diff;
mod manual_sync;
mod router_ini;
mod rpc_guard;
mod simple_args;
mod swap_yaml;
mod tokenize;
mod types;

pub use cli_builder::{build_engine_plan, generate_manual_template};
pub use diff::{CliDiffResult, DiffKind, compute_cli_diff};
pub use manual_sync::sync_simple_from_manual_flags;
pub use router_ini::build_routing_set_ini;
pub use rpc_guard::{rewrite_rpc_endpoint_in_args, strip_offline_rpc_and_multi_gpu_flags};
pub use swap_yaml::build_routing_set_yaml;
pub use tokenize::{ensure_swap_port_in_args, format_cli_preview, quote_arg, split_quoted_args};
pub use types::{
    AdaptedLaunchPlan, EnginePlan, LaunchAdapterFn, PlanRequest, run_launch_adapter,
    set_launch_adapter,
};