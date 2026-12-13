# AGENTS.md — AI Control Center v2.0.0 Engineering Guide

Read `REPO_INDEX.toml` first before opening source files. Every `.rs` file in `src/` starts with a 5-line `//!` machine header (`MODULE`, `OWNS`, `DEPENDS_ON`, `INVARIANTS`, `TESTS`) and is capped at **350 lines** (enforced by `tests/arch_guards.rs`).

## Architecture (3-Tier Clean v2.0.0)
- **Tier 1 (Core, public):** Default Cargo build (`cargo build --release`).
- **Tier 2 (Plus, public):** `--features plus`. Adds `mcpo`, companion services, quick scripts, Help drawer, and Primary <-> Secondary LAN orchestration.
- **Tier 3 (Personal, private external crate):** Depends on `ai-control-center` with `features = ["plus"]` and injects defaults/assets/adapters via `AppPatch` in `src/lib.rs`. Never commit personal paths, LAN IPs, or hardware names to this public repository.

## Mandatory Rules (Checked by `tests/arch_guards.rs`)
1. Every `.rs` file under `src/` must stay `<= 350` lines and carry the 5-line `//!` machine header.
2. Whenever you add, rename, or remove any file under `src/`, update `REPO_INDEX.toml` in the same commit.
3. Keep direct dependencies in `Cargo.toml` at `<= 5` (`eframe`, `serde`, `toml`, `rfd`, `image`).
4. Never use `gen` as an identifier (reserved keyword in Rust 2024).
5. Always use `Path::join` in tests so Linux (`ubuntu-24.04`) and Windows pass identically.
6. Zero unconditional `request_repaint()` calls (`0.0%` idle CPU target).
7. Pass all four checks before committing:
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo clippy --all-targets --features plus -- -D warnings`
   - `cargo test`
   - `cargo test --features plus`