# Changelog

All notable changes to **AI Control Center** are documented here.

## [v2.0.0] - 2026-12-17

### Added
- **Clean v2.0 Modular Architecture:** Rebuilt on a zero-spawn platform layer, unified `EnginePlan` pipeline, unidirectional `AppAction` command bus, 4 typed `mpsc` background workers, and stateless `ui/kit` + `ui/views` modules.
- **Declarative Engine Schemas (`assets/schemas/*.toml`):** Migrated built-in engine definitions (`llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`) to binary-verified declarative TOML schemas with automatic upgrade from legacy v1.x schema files.
- **Clean `config.toml` Format & Automatic v1.9 Migration:** Introduced structured `config.toml` persistence with automatic one-time migration from legacy `control_center_config_v3.toml`.
- **Live Classic 1.9 / Modern 2.0 UI Style Switcher & System Tray:** Switch between Classic 1.9 and Modern 2.0 styling live in Appearance, with close-to-tray behaviour on Windows.
- **Inspector Flag Labels, Dual Search & Vision Support:** Displays CLI `(--flag)` labels beside parameter names across all engines, matches both parameter names and CLI flags in Inspector search, and adds `mmproj` + `strata-vision` (`GPU`/`CPU`) pickers for PolyStrata and Strata.
- **Split `Paired` + `RPC` / `Local` Routing Set Pills:** Displays a dedicated `Paired` badge alongside live `RPC` / `Local` status on `PairedFallback` Routing Set chips and syncs live `rpc_online` state across launches and LAN status updates.

### Changed
- Removed the discontinued `Project Maya` built-in schema (`assets/schemas/maya.toml`).
- Hardened two-way Simple <-> Manual CLI sync, VRAM Margin handling (`0` / blank), and `PairedFallback` twin resolution.
- Native Secondary auto-launch for `RustingStrata` `rpc-worker` is deferred to `v2.1.0`; `v2.0.0` documents manual PowerShell `rpc-worker` launch in `README.md`.
## [v1.9.0] - 2026-12-12

### Added
- **Global Auto-Unload Timer (`MM:SS`):** Bumps default idle unload from 5 minutes to **10:00 (`600s`)** with a compact **Auto-Unload** card in the Hamburger menu (`Idle Dismount` switch + exact `Min : Sec` inputs + `Save Timer`). Live-syncs `ttl:` into `llama-swap.yaml` via `-watch-config` and enforces an idle watchdog on direct single-profile launches.
- **Real-Time `PP / TG` Telemetry Across All Engines:** Combines a zero-overhead universal console stream parser (`llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`, `Maya`) with an active-only `500 ms` `/slots` mid-stream poller (0% idle CPU, auto-disables on `404`/`405`). Displays Primary `PP / TG` beside Primary VRAM/Shared (locked to last turn's speeds between turns), pairs Peer-mode Secondary `PP / TG` beside Secondary VRAM/Shared (`Plus`, extended backward-compatible `/status` payload), and adds a pinned live speed strip inside the Engine Console window.
- **Dual `Total VRAM` + `LLM` Telemetry (Primary & Secondary, Windows + Linux):** Tracks exact dedicated VRAM consumed by the managed LLM engine/RPC process tree (`GPU Process Memory` via Windows PDH; `nvidia-smi --query-compute-apps` / DRM `fdinfo` on Linux) alongside `Total VRAM` as two same-scale stacked bars (and stacked monospace numbers in compact mode), plus an `OS / Other` breakdown in tooltips.
- **Responsive Single-Row Telemetry Header (`Bars -> Numbers`):** Automatically steps Strip 2 from full bars/sparklines down to compact stacked monospace numbers with a `24 px` hysteresis buffer as horizontal space narrows, restoring bars automatically when space opens up.
- **Compact `Services (N/M)` Header Popover & Process Detection (`Plus`):** Consolidates enabled Companion Services and `mcpo` into a single status-dot dropdown pill on Strip 1 to keep the header single-row, and adds an optional zero-spawn executable-name probe (`check_process`) for services that do not expose a local TCP port.
- **One-Click Sync to OpenCode (`$OPENCODE_CONFIG`):** Adds zero-dependency order-preserving JSON **`Sync OpenCode`** and **`Unsync`** actions on the Routing Sets bar (plus an optional path override in `Setup -> Paths & Folders`). Syncs directly from `StackConfig` in exact UI order while preserving `$schema`, unrelated providers, and existing `apiKey` / per-model overrides.

### Changed
- Gated Secondary LAN RPC auto-wake and lock strictly to `llama_cpp` and `ik_llama` profiles with `use_rpc` enabled (non-RPC engines like RustingStrata, PolyStrata, Strata, Basalt, and Maya never wake or lock Secondary).
- Moved the live `llama-swap` active model pill out of Strip 2 into the Launch & Routing bar (and removed the redundant idle badge) to free horizontal telemetry space.
- Omitted unused `[[engines.*.presets]]` arrays when serializing `engine_schemas.toml` (deserialization stays backward-compatible).
- Expanded `tests/v1_7_contract_suite.rs` with `v1.9.0` contract tests covering global auto-unload TTLs, live speed tracking, OpenCode sync/unsync, and Peer speed telemetry.

## [v1.8.0] - 2026-12-11

### Added
- **Deep GGUF Capability Prober (`ModelCapabilities`):** Extends the cached header prober (zero UI-thread I/O) to inspect `tokenizer.chat_template` and model architecture metadata—detecting reasoning modes (`None`, `Binary`, discrete `reasoning_effort` levels, or numeric effort), Mixture-of-Experts (`is_moe`), baked-in MTP (`has_baked_mtp`), sliding-window attention (`has_swa`), and recurrent/SSM/DeltaNet layers (`is_recurrent`), with safe `unknown()` fallback for non-GGUF formats.
- **Capability-Gated Adaptive Inspector (`engine_schemas.toml` v13):** Adds `requires_model_cap` predicates with non-destructive `v12 -> v13` auto-upgrade across all 8 engines. Hides irrelevant MoE, reasoning, SWA, recurrent, and baked-MTP controls automatically, narrows discrete `reasoning_effort` dropdowns to detected template levels, warns against `-nkvo` / `--ctx-checkpoints` on recurrent LAN RPC profiles, and includes a per-inspector **`Show All (N hidden)`** escape hatch.
- **Native `--reasoning-effort` Two-Way Sync:** Supports modern `llama.cpp` `--reasoning-effort` flags (space and `=` forms) alongside `--chat-template-kwargs` and `--reasoning` across Simple Mode, Advanced Manual Flags, and `models.ini`.
- **Smart Multi-GPU Guard on Offline RPC Fallback:** Automatically strips `-dev` / `--device` (RPC/multi-device), `-ts` / `--tensor-split`, and `-mg` / `--main-gpu` alongside `--rpc` when an `Auto` RPC profile falls back locally, while keeping online launches, manual templates, and local dual-GPU profiles intact.
- **Dual-Port Secondary Diagnostic & Auto-Wake / Auto-Standby LAN RPC (`Plus`):** Upgrades `Setup -> LAN & Nodes` with a one-click **`Test Dual-Port (Ctrl + RPC)`** check to distinguish firewall blocks from offline/standby nodes; automatically wakes Secondary from `Standby` into the matching `llama.cpp` or `ik_llama` RPC worker before launch (with instant wake-on-POST) and returns Secondary to `Standby` (`0 MB` VRAM) when an RPC session unloads.

### Changed
- Finished remaining Pass C capsule toggles and inline numeric unit suffixes across the Inspector and Setup pages.
- Expanded `tests/v1_7_contract_suite.rs` with GGUF capability fixtures, `v13` schema predicate filtering, `--reasoning-effort` sync, offline multi-GPU flag stripping, and Secondary wake-callback contract tests.

## [v1.7.0] - 2026-12-08

### Added
- **OS-Default Surface Theme (`System` Mode):** Detects Windows (`AppsUseLightTheme`) and Linux desktop theme preferences with zero extra dependencies. Defaults to **System** (OS Light -> Warm Matte Light, OS Dark -> OLED Black) and syncs automatically until you select a fixed theme once in **Appearance -> Surface Theme**.
- **Secondary PC Filled Telemetry Bars (`Plus`):** Upgraded the Primary header's remote Secondary node VRAM and Shared GPU readouts from plain text to the same filled `telemetry_meter` capsule bars and optional 60-second gradient sparklines used for the local GPU.
- **Reorderable Routing Set Tabs & Vector Micro-Icons:** Added left/right reorder controls under Routing Set tabs in Edit Mode and replaced raw ASCII `<`, `>`, and `X` micro-buttons across Routing Sets, Linked Model chips, search, and Setup with painted vector icon controls.
- **Pass C Visual Polish:** Converted remaining Setup and Routing Set checkboxes to animated sliding capsule toggles; upgraded Routing Set tabs and Linked Model chips with `5 px` engine-color dots and `1st` / `RPC` micro-pills; added `Active` and `N tuned` status pills to Inspector section headers; made **`Save Changes`** stay calm/muted until edits are pending; and added inline `MiB` / `GiB` / `s` / `tok` unit suffixes to numeric Inspector inputs.
- **Modular Codebase, Contract Tests & AI Repository Index:** Split the largest config and UI modules (`engine_schema/`, `cli/`, `schema/`, `inspector/`, `widgets/`, `header/`) into focused submodules with zero behavioral changes, added a black-box integration contract suite (`tests/v1_7_contract_suite.rs`), and added `AGENTS.md` + `REPO_INDEX.toml` for fast machine-readable navigation.
## [v1.6.0] - 2026-12-06

### Added
- **Tactile Native Visual Overhaul:** Bundled OFL **Inter** and **JetBrains Mono** fonts, 4-layer surface elevation alongside true `#000000` OLED Black (`#20242E` quiet hairlines), per-theme saved accent colors (`accent_oled_rgb`, `accent_grey_rgb`, `accent_light_rgb`), animated Apple-style sliding capsule toggles, full-width disclosure headers with painted vector chevrons, Apple Storage-style segmented `vram_budget_bar`, translucent 60-second gradient-underlay VRAM/Shared sparklines, and floating auto-hiding thin scrollbars.
- **Collapsible Navigation Drawer & Split Setup Pages:** Added a genuine `egui::Panel::left` Hamburger drawer (stays open across clicks; close via `[ ≡ ]`, `X`, or `Esc`), split Setup into dedicated `Paths & Folders`, `Engines & Schemas`, `LAN & Nodes`, and `Appearance` pages, pinned **Stop All** in a dedicated far-right header slot, and added stealth title-click Edit Mode toggling.
- **Live 2-Axis Percentage Layout & Draggable Splitter:** Replaced fixed pixel ceilings with real-time percentage scaling from `1020x620` to full screen, featuring a full-width Launch & Routing Deck with an `8 px` draggable vertical splitter (`18%–58%`, double-click reset) above a `30% / 70%` Model Groups & Inspector split.
- **Engine Schemas `v10` & RustingStrata `1.5.2` Parity:** Added an isolated **`ik_llama.cpp`** schema (`Fused MoE / MLA / RTR / Graph Split`), expanded binary-verified schemas for **Strata**, **PolyStrata**, **Basalt**, and **Project Maya** (with binary-pick auto-detection), and upgraded **RustingStrata** to full `1.5.2` flag parity—including TurboQuant KV, independent `--k` / `--v`, a mutually exclusive **`Unified (--kv)` | `Separate (--k / --v)`** segmented toggle, and non-destructive `engine_schemas.toml` auto-upgrade (`v2` -> `v10`).

### Changed
- Replaced the wrapped Quick Presets button grid with a compact single-line **`Choose preset...`** dropdown + **`Reset`** button across all schema engines (`RustingStrata`, `PolyStrata`, `Strata`, `ik_llama`, `Basalt`, `Maya`).
- Replaced the Context Size button strip with a right-aligned **`Context Size`** dropdown (`8k`–`256k` + `Custom...` shorthand entry) and anchored **`Enable`** capsule toggles flush-right on `mmproj` and `Draft / MTP` rows.
- Cleared `required_probed_flag` gates on RustingStrata options so single-letter and subcommand flags (`--k`, `--v`) always remain visible regardless of cached `--help` probes.
- Removed `screenshots/personal.png` and updated `README.md` with refreshed v1.6 screenshots and SIL OFL 1.1 font attribution.

## [v1.5.0] - 2026-12-02

### Added
- **Engine Families & Versions ("Group & Sub-Group") Library:** Organize multiple engine builds under collapsible families (`llama.cpp`, `PolyStrata`, `RustingStrata`, `Strata`, `Basalt`, `Project Maya`, and `Generic / Custom`) with per-family schemas, colors, and nested versions. Existing `saved_engines` entries auto-migrate on load while preserving profile bindings.
- **Background `Probe Flags` Binary Inspection:** Click **Probe** on any engine version to run `<exe> --help` (with automatic `serve --help` fallback for subcommand CLIs) and `--version` on a background thread, caching detected CLI flags and version strings without blocking the UI.
- **Declarative Multi-Engine Schema Registry & Dynamic Simple Mode Inspector:** Switching a profile's Engine Family or Version automatically swaps Simple Mode controls to match the bound engine—including native **PolyStrata (`strata-poly`)** controls (`--attn-requant`, `--loop-bf16`, `--expert-swaps`, `--tail-skip`, `--vram-pool`, `--vram-reserve-mib`, `--kv`, `--draft-model`, and same-PC multi-GPU) with one-click **Small-Card Preset (8 GB)**, **Zero-Swap Speed**, and **Reset Defaults** presets.
- **Capability & Version Gating:** Automatically hides LAN `--rpc` controls on non-RPC engines (`supports_rpc = false`), filters Simple Mode options against cached `probed_flags`, and shows an amber non-destructive notice when switching to an older build that omits previously configured flags.
- **Format-Aware Model Scanning, Schema CLI Builder & Live Diff:** Filters model pickers by engine format (`.gguf`, `.basalt`, `.json`), wires full two-way Simple <-> Advanced flag sync across all 7 engine schemas, merges family + version environment variables into direct launches and `llama-swap.yaml` (`${PORT}`-safe with schema default `checkEndpoint`), and reflects exact per-engine CLI diffs in the **Code / YAML** drawer.
- **Unified Live-Reloadable `engine_schemas.toml`:** Auto-generates an external `engine_schemas.toml` beside `control_center_config_v3.toml` serving as the runtime source of truth for all 7 engine families (`llama_cpp`, `polystrata`, `rustingstrata`, `strata`, `basalt`, `maya`, `generic_custom`)—including dropdown choices, presets, flags, and extra sections—with in-app **Edit `engine_schemas.toml`**, **Reload Schemas** (no restart/recompile), and **Reset Defaults** (`.toml.bak` backup) controls.

### Changed
- Replaced the flat profile engine dropdown in Edit Mode with paired **Engine Family** and **Version** pickers, and added `8k`-`256k` quick context presets plus expanded PolyStrata KV (`q4_0`, `k8v4`, `int8k`), Attn Requant (`q6_k`, `q8_0`), and numeric Thinking Effort labels.
- Expanded the unit test suite to 63 Core / 69 Plus tests covering schema auto-migration, `--help`/`--version` flag parsing, PolyStrata preset & probe gating, multi-engine CLI generation, two-way sync, format-aware scanning, live CLI diffs, and `engine_schemas.toml` round-tripping.
## [v1.4.0] - 2026-12-01

### Added
- **Multi-Machine LAN Orchestration (Plus):** Configure one-way **Standalone**, **Primary**, or **Secondary** node roles with a Bearer-authenticated LAN HTTP/JSON control protocol (`control_port`, default `11450`) and optional Primary IP allowlist.
- **Secondary 3-State Mutex & PID Tracking (Plus):** Secondary enforces clean mutual exclusion across **Standby**, **Peer** (shared LAN `llama-swap` server with remote model switching via `POST /peer/load`), and **RPC** (`ggml-rpc-server` tracked in `running_state.toml` with optional opt-in Pre-RPC VRAM cleanup), plus subtle cyan/amber `[SECONDARY]` header indicators.
- **Primary Conditional Telemetry, Active-RPC Lock & Tray Shortcuts (Plus):** Displays Secondary stacked `VRAM` / `Shared` telemetry beside local GPUs only when online, adds an interactive `[ Standby ] [ Peer ] [ RPC ]` header control pill with non-disruptive **Reload Now**, enforces a two-sided `423 Locked` active-RPC lease (with crash expiry & Force Unlock), and exposes Secondary mode shortcuts in the Windows System Tray.
- **Local Multi-GPU Recognition & Active-Use VRAM Display:** Detects multiple local GPUs via `nvidia-smi`, surfaces `GPU1`+ alongside `GPU0` whenever secondary local GPUs are actively used (`>= 256 MiB`), shows full per-GPU + pooled VRAM hover details, and evaluates the Pre-Launch GGUF VRAM Estimator against pooled local VRAM.

### Changed
- Added GitHub Actions `concurrency` cancellation for stale tag runs and expanded the unit test suite to 52 Core / 58 Plus tests.

## [v1.3.0] - 2026-11-30

### Added
- **Per-Profile RPC Policies & Linked `RPC <-> Local` Pairs:** Choose `Auto (Strip --rpc)`, `Strict (Require RPC)`, or `Paired Fallback (Local Twin)` per profile. When a paired RPC node is offline, direct launches, `llama-swap.yaml`, and `models.ini` switch cleanly to the linked local twin (including its alias and startup preload), with live `RPC` / `RPC <-> Local` routing badges.
- **Non-Intrusive RPC Monitoring & Event-Driven Failover:** Removed periodic background TCP polling on the RPC port so `ggml-rpc-server` is never spammed or interrupted mid-load; shows `RPC: Active` during live sessions and triggers failover only on actual RPC socket errors or unexpected backend exits.
- **Session-Scoped `1st` Startup Model Override:** Click any Routing Set chip to inspect and temporarily promote it as the first loaded model (`llama-swap` preload / `models.ini` ordering) for the current session without altering your saved default, with a one-click **Reset 1st** control.
- **Dedicated `mmproj` & `MTP / Draft` Folders, Checkboxes & Auto-Match:** Configure separate optional `mmproj` and `MTP / Draft` folders in **Edit Mode -> SETUP**, toggle `Use mmproj (--mmproj)` and `Use External MTP / Draft (--model-draft)` with folder dropdowns, **Auto** token matching, Rescan/Pick dialogs, and pre-launch file validation.
- **Custom-Engine Aux Flag Sync & Parallel (`-np`) Control:** Exposed `Parallel (-np)` with tooltips in Simple Mode and added full two-way Simple <-> Advanced CLI sync for `--mmproj`, `--mtp-model` / `--model-draft`, and `-np` / `--parallel` across both `llama.cpp` and custom engines (such as RustingStrata).
- **5-Zone Operational Header & Thin Status Bar:** Reorganized the top bar into Services, Consoles + Stop All (which also closes open console windows), Stacked VRAM/Shared telemetry, Live RPC status pill, and Tools popover, paired with a compact bottom status bar and improved theme contrast.

### Changed
- Expanded the unit test suite to 50 tests across Core and Plus covering paired RPC fallback, per-profile policies, session preload overrides, separate `mmproj`/`MTP` directories, auto-matching, and custom-engine two-way CLI sync.

## [v1.2.0] - 2026-11-28

### Added
- **Centralized Secondary Node & Auto-RPC Fallback:** Configure a LAN secondary node once in Setup (host, RPC port, peer port, live TCP probe, and `Auto` / `Strict` fallback policy). Profiles automatically inherit the secondary RPC endpoint and drop `--rpc` cleanly when the node is offline under `Auto`.
- **`llama-swap` Peers, Concurrent Groups & `checkEndpoint`:** Visual editors for `peers:` (with one-click **+ From Secondary Node**), `groups:` (`swap`, `exclusive`, `persistent`), per-profile `checkEndpoint`, and automatic same-IP **RPC + Peer host collision warnings** in the sidebar, YAML drawer, and launch log.
- **Live Telemetry (Dedicated VRAM + Shared GPU Memory + `/running`):** Background poller surfaces live Dedicated VRAM (`nvidia-smi` with WDDM/DRM fallback), live Shared GPU memory (Win32 PDH / Linux GTT), System RAM hover details, active `llama-swap` models, **Soft Unload** (`/api/models/unload` with `/unload` fallback), and **Swap /ui** quick link.
- **Pre-Launch GGUF VRAM Estimator:** Extended GGUF header probe reads attention KV head metadata to estimate weights, KV cache, buffer overhead, and RAM offload against your local GPU before launch.
- **System Tray, Profile Search & Portable Export/Import:** Opt-in Windows **Close to System Tray** (`Show`, `Open Browser`, `Soft Unload`, `Stop All`, `Quit`), instant sidebar search across families/profiles, and path-stripped `.toml` profile export/import with automatic GGUF re-linking.
- **Two-Way Simple <-> Advanced CLI Sync:** Edits in Simple Mode update Advanced Manual Flags live, and edits in Advanced Mode parse cleanly back into Simple controls (routing unrecognized flags to **Extra Args**) while preserving Auto/Strict RPC handling.

### Changed
- Modularized `src/config/`, `src/runtime/`, and `src/ui/` into focused submodules with 39 unit tests.
- Hardened cross-platform `rfd` file dialogs against blank/missing directories on Linux and added strict `cargo clippy --all-targets -- -D warnings` gates for Core and Plus in GitHub Actions CI.
- Enforced consistent `LF` line endings via `.gitattributes` and derived Core/Plus runtime version labels directly from `Cargo.toml`.

## [v1.1.0]

### Added
- Tracked PID + start-time process ownership (`running_state.toml`) for safe cross-platform stops and restarts.
- Live `llama-swap.yaml` synchronization on config save and expanded multi-engine routing controls.

## [v1.0.0]

### Added
- Initial public release of **AI Control Center Core** and **Plus** for Windows and Linux (`eframe`/`egui`).
