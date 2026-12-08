# AGENTS.md - AI Control Center Repository Guide

Read `REPO_INDEX.toml` first before scanning source files. It lists every module, line count, change route, invariant, and build/test command in a compact token budget.

## Architecture (3-Tier Overlay)
- **Tier 1 (Core, public):** Default Cargo build (`cargo build --release`). Multi-engine launcher, `llama-swap.yaml` / `models.ini` generation, Simple <-> Advanced two-way sync, live `engine_schemas.toml`, GPU telemetry.
- **Tier 2 (Plus, public):** `--features plus`. Adds `mcpo`, companion services, quick scripts, and Primary <-> Secondary LAN orchestration (`node_sync.rs`, remote VRAM/Shared telemetry bars, Peer/RPC switching).
- **Tier 3 (Personal, private external crate):** Depends on `ai-control-center` with `features = ["plus"]` and injects branding, defaults, embedded assets, and custom launch adapters via `AppPatch` in `src/lib.rs`. Never place personal paths, LAN IPs, hostnames, or hardware specs in this public repository.

## Fast Operating Workflow
1. Look up your task under `[[change_routes]]` in `REPO_INDEX.toml` to open only the 1-3 relevant files.
2. Respect every rule in `[invariants]` (`REPO_INDEX.toml`) - especially `#[serde(default)]` on new config fields, Rust 2024 reserved `gen`, `Path::join` in tests for Linux CI, and strict `0.0%` idle CPU (no constant `request_repaint()`).
3. When bumping the app version: update `version = "X.Y.Z"` in `Cargo.toml` (and in any downstream overlay crate's `Cargo.toml`) plus `CHANGELOG.md`. Every in-app version string reads `env!("CARGO_PKG_VERSION")` dynamically via `AppPatch::effective_version()`.
4. Always pass all four verification checks before committing:
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo clippy --all-targets --features plus -- -D warnings`
   - `cargo test`
   - `cargo test --features plus`