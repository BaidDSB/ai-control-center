# AI Control Center

A fast, native, cross-platform (Windows & Linux) Rust desktop control plane for running, tuning, and hot-swapping local LLM engines (`llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`, and custom CLIs), `llama-swap` routing sets, web frontends, live GPU telemetry, and multi-machine LAN pooling — built on **5 lean dependencies** with **0.0% idle CPU**.

## Why Use AI Control Center

- **All Your Engines in One Place:** Run `llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`, and custom CLIs from a single native dashboard.
- **Seamless Model Hot-Swapping:** Mix different models and engines inside one chat session with automatic `llama-swap` YAML hot-sync (`-watch-config`) or native `llama.cpp` Router (`models.ini`).
- **Adaptive GGUF Inspector:** Probes GGUF headers and chat templates to surface capability badges (`MoE`, `Dense`, `Pure Instruct`, `Reasoning`, `Baked MTP`, `SWA`, `Recurrent/SSM`), hide irrelevant options, show CLI `(--flag)` labels with dual name/flag search, and sync live between Simple controls and Manual Flags.
- **Live Dedicated, LLM & Shared GPU Telemetry:** Track **Total VRAM** and **LLM Process VRAM** side by side, spot silent Windows Shared GPU / Linux GTT spillover, and monitor live **`PP / TG`** token speeds across every engine.
- **LAN RPC GPU Pooling & Failover:** Pool VRAM from a second PC over your local network with per-profile `Auto`, `Strict`, and `PairedFallback` (`Paired` + live `RPC` / `Local` pills) policies.
- **Multi-Machine Orchestration (Plus):** Auto-wake a Secondary PC from **Standby** into the matching `llama.cpp` or `ik_llama.cpp` **RPC** worker on launch, return it to **Standby** on unload, or switch cleanly to **Peer** mode.
- **Editable Engine Schemas:** Built-in engine flags, dropdowns, capability rules, and tooltips live in `engine_schemas.toml` and reload live without recompiling.
- **Native, Crisp & Lightweight:** Bundled **Inter** & **JetBrains Mono** fonts, live **Classic 1.9 / Modern 2.0** UI switcher, three themes (**True `#000000` OLED Black**, **Dark Grey**, **Warm Matte Light**), Windows close-to-tray support, and **0.0% idle CPU**.
- **Safe Process Lifecycle:** Re-attaches to running servers via `running_state.toml`, checks port conflicts before spawning, enforces an optional **Global Auto-Unload Timer (`MM:SS`)**, and logs OOM/CUDA/CLI failures automatically.

## Screenshots

### Core
![Core 1](https://raw.githubusercontent.com/BaidDSB/ai-control-center/refs/heads/main/screenshots/core-1.png)

![Core 2](https://raw.githubusercontent.com/BaidDSB/ai-control-center/refs/heads/main/screenshots/core-2.png)

### Plus
![Plus 1](https://raw.githubusercontent.com/BaidDSB/ai-control-center/refs/heads/main/screenshots/plus-1.png)

![Plus 2](https://raw.githubusercontent.com/BaidDSB/ai-control-center/refs/heads/main/screenshots/plus-2.png)

### Live Multi-Engine & Model Hot-Swapping Proof
![Live multi-engine and model hot-swapping proof](https://raw.githubusercontent.com/BaidDSB/ai-control-center/refs/heads/main/screenshots/proof.png)

---

## Core vs. Plus

AI Control Center ships in two free editions built from the same codebase (`--features plus` enables Plus):

| Feature | **Core** | **Plus** |
| :--- | :---: | :---: |
| Single portable executable (Windows & Linux) with embedded app icon | ✅ | ✅ |
| Multi-Engine Library (`llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`, custom CLIs) | ✅ | ✅ |
| Live-reloadable declarative `engine_schemas.toml` & background `Probe Flags` | ✅ | ✅ |
| Adaptive GGUF Inspector, `(--flag)` labels, dual search & VRAM Estimator | ✅ | ✅ |
| Multi-model Routing Sets (`llama-swap` YAML & `llama.cpp` Router INI) + `Sync OpenCode` | ✅ | ✅ |
| Generic Web Frontend launcher + `Open Browser` + Global Auto-Unload Timer | ✅ | ✅ |
| Dual `Total` + `LLM` VRAM telemetry, Shared/GTT tracking & live `PP / TG` speeds | ✅ | ✅ |
| Live Color-Coded CLI / YAML / INI Diff drawer (`Code / YAML`) & Floating Consoles | ✅ | ✅ |
| Classic 1.9 / Modern 2.0 UI switcher, 3 Themes, Custom Accents & System Tray | ✅ | ✅ |
| Remote GPU pooling (`--rpc`) with `Auto`, `Strict`, and `PairedFallback` policies | ✅ | ✅ |
| **External `Help` Markdown notes drawer** (per-model & per-engine notes) | — | ✅ |
| **Companion Services** (`Services (N/M)` header popover with TCP or process detection) | — | ✅ |
| **Quick-Action Scripts** (one-click terminal actions for updaters/utilities) | — | ✅ |
| **Optional `mcpo` MCP-to-OpenAPI proxy toggle** | — | ✅ |
| **Multi-Machine LAN Orchestration** (`Primary` / `Secondary` Standby, Peer, RPC & remote VRAM/`PP / TG`) | — | ✅ |

- **Core:** Focused local inference launcher for engines, Routing Sets, tuning, telemetry, and a web frontend.
- **Plus:** Everything in Core, plus multi-machine LAN control, sidecar service management, scripts, `mcpo`, and per-model Markdown notes. Unused Plus controls stay hidden until configured.

---

## Quick Start (Windows & Linux)

### 1. Download & Extract

Download the archive for your OS and edition from the [Releases](https://github.com/BaidDSB/ai-control-center/releases) page:

- **Windows (64-bit):**
  - `ai-control-center-core-v2.0.0-win64.zip` (`AI Control Center Core v2.0.0.exe`)
  - `ai-control-center-plus-v2.0.0-win64.zip` (`AI Control Center Plus v2.0.0.exe` + `help.example.md`)
- **Linux (x64, Ubuntu 24.04 / `glibc 2.39`+):**
  - `ai-control-center-core-v2.0.0-linux-x64.tar.gz` (`ai-control-center-core-v2.0.0`)
  - `ai-control-center-plus-v2.0.0-linux-x64.tar.gz` (`ai-control-center-plus-v2.0.0` + `help.example.md`)

Extract to any writable folder (for example `C:\LocalAI\` or `~/ai-control-center/`).

> **Linux Runtime Libraries:** GTK3 is required for native file pickers, and a clipboard utility enables Copy/Paste:
> ```bash
> # Ubuntu / Debian / Linux Mint
> sudo apt install libgtk-3-0 wl-clipboard xclip
> ```
> *(Wayland uses `wl-clipboard`; X11 uses `xclip` or `xsel`.)*

### 2. Portable Configuration & Upgrade Migration

- **Writable folder:** Stores `config.toml`, `engine_schemas.toml`, `llama-swap.yaml`, `models.ini`, and `running_state.toml` right next to the executable.
- **Read-only system folder** (e.g., `/usr/local/bin`): Automatically stores configuration in:
  - **Linux:** `~/.config/ai-control-center/`
  - **Windows:** `%APPDATA%\ai-control-center\`
- **Upgrading from v1.x:** Existing `control_center_config_v3.toml` and legacy v1.x `engine_schemas.toml` files are migrated automatically on first launch.

### 3. First Launch

1. Launch **AI Control Center Core v2.0.0** or **Plus v2.0.0**.
2. Open **Setup** from the navigation menu (or toggle **Edit Mode** in the top bar).
3. Configure:
   - **Paths & Folders:** Your **Models Folder** (scanned recursively for `.gguf` files), optional **`mmproj`** and **`Draft / MTP`** folders, and your **`llama-swap`** binary.
   - **Engines:** Register your engine families and builds (`llama.cpp`, `ik_llama.cpp`, `RustingStrata`, `PolyStrata`, `Strata`, `Basalt`, or custom CLIs) with custom badge colours and optional environment variables.
   - **Frontend (Optional):** Point to Open WebUI or any local chat UI (`serve --port {port}`).
4. Select a `.gguf` file on a profile, click **Save Changes**, and click **LOAD**.

---

## Core Capabilities

### 1. Multi-Engine Library & Declarative Schemas
- **Engine Families & Versions:** Group multiple builds under one engine family with custom badge colours, environment variables, and background **`Probe Flags`** (`--help` / `--version`) capability checks.
- **Live-Reloadable `engine_schemas.toml`:** All supported engine sections, dropdowns, capability predicates, flag mappings, and tooltips live in an editable TOML file beside `config.toml` and can be reloaded live without restarting.
- **Custom Engines & Placeholder Expansion:** Custom CLIs skip built-in `llama.cpp` flags and expand `{model}`, `{ctx}`, `{host}`, `{port}`, and `{addr}` placeholders directly. When generating `llama-swap.yaml`, hardcoded `--port`, `-p`, `--addr`, `--listen`, and `--bind` flags are automatically rewritten to `${PORT}`.

### 2. Adaptive GGUF Inspector & Two-Way CLI Sync
- **GGUF Capability Detection:** Inspects `.gguf` headers and embedded chat templates to display model size, architecture, layer count, max context, and capability badges (`MoE`, `Dense`, `Pure Instruct`, `Reasoning`, `Baked MTP`, `SWA`, `Recurrent/SSM`), narrowing discrete `reasoning_effort` options automatically.
- **CLI Flag Labels & Dual Search:** Displays each option's exact CLI flag (`--flag`) beside its label across all engines; the Inspector search bar matches both parameter names and CLI flags, with a one-click **`Show All`** escape hatch.
- **Vision & Speculative Support:** Auto-matches dedicated **`mmproj`** and **`Draft / MTP`** folders, including `mmproj` and `strata-vision` (`GPU`/`CPU`) pickers for PolyStrata and Strata.
- **Pre-Launch VRAM Estimator:** Estimates model weights, KV cache, and runtime overhead against available VRAM before loading.
- **Two-Way Simple <-> Manual Sync:** Switch freely between Simple controls and raw Manual Flags with live synchronization and a colour-coded CLI / YAML / INI diff in the **`Code / YAML`** drawer.

### 3. Routing Sets, Auto-Unload & OpenCode Sync
- **`llama-swap` (`llama-swap.yaml`) & `llama.cpp` Router (`models.ini`):** Bundle multiple profiles—even across different engines—into one hot-swappable Routing Set. Saving edits while `llama-swap` is running hot-syncs `llama-swap.yaml` automatically via `-watch-config`.
- **Session `1st` Preload & Portable Bundles:** Click any chip in a Routing Set to promote it as the session's startup preload (`Reset 1st` restores the default), and export/import path-stripped `.toml` profile bundles.
- **Global Auto-Unload Timer (`MM:SS`):** Configure automatic idle model unloading (default `10:00`) from the navigation menu; syncs `ttl:` into `llama-swap.yaml` and runs a watchdog on direct single-profile launches.
- **One-Click `Sync OpenCode` / `Unsync`:** Syncs your active Routing Set directly into `$OPENCODE_CONFIG` in exact UI order while preserving `$schema`, unrelated providers, and existing `apiKey` or per-model overrides.

### 4. Real-Time Telemetry & Responsive Header
- **Dual `Total VRAM` + `LLM` Bars (Windows & Linux):** Tracks dedicated VRAM used by the managed LLM/RPC process tree alongside total GPU VRAM, with Windows Shared GPU / Linux GTT spillover and `OS / Other` tooltips.
- **Universal Live `PP / TG` Speeds:** Combines a zero-overhead console stream parser across all built-in engines with an active-only `500 ms` `/slots` mid-stream poller (0% idle CPU) plus a pinned live speed strip inside the Engine Console window.
- **Responsive Single-Row Telemetry:** Automatically steps from full bars and 60-second sparklines down to compact monospace numbers when the window narrows.

### 5. LAN RPC Pooling & Failover Policies
- **Per-Profile RPC Policies:** Choose `Auto` (strip RPC and multi-GPU split flags if the worker is unreachable), `Strict` (refuse launch / stop on disconnect), or `PairedFallback` (swap cleanly to a linked local twin profile when RPC is offline).
- **Live `Paired` + `RPC` / `Local` Chips:** Routing Set chips display a dedicated **`Paired`** badge alongside live **`RPC`** / **`Local`** status that updates automatically on launch and LAN state changes.
- **RustingStrata LAN RPC (`v2.0.0` Note):** Native Secondary auto-launch for `rustingstrata rpc-worker` is planned for `v2.1.0`. In `v2.0.0`, start the worker manually on the Secondary PC via PowerShell:
  ```powershell
  .\rustingstrata-windows-x86_64.exe rpc-worker --addr 0.0.0.0:50052
  ```
  Then point your Primary RustingStrata profile's `--rpc` flag to `<SECONDARY_IP>:50052`.

### 6. Desktop Ergonomics & Safety
- **Live Classic 1.9 / Modern 2.0 UI Switcher:** Switch visual styles and themes (**True `#000000` OLED Black**, **Dark Grey**, **Warm Matte Light**) plus custom accent colours live in **Appearance**.
- **2-Axis Workspace & Floating Consoles:** Smooth resizing from `1020×620` upwards with a draggable splitter (`18%–58%`), non-destructive floating Engine and Frontend consoles, an automatic **Error Log**, and Windows close-to-tray support.

---

## Plus Edition Features

All Plus features are configured in **Setup** and remain hidden when unused:

1. **Multi-Machine LAN Orchestration (`Primary` / `Secondary`):** Connect two AI Control Center Plus instances over a Bearer-authenticated HTTP/JSON port. Auto-wake Secondary from **Standby** into the matching `llama.cpp` or `ik_llama.cpp` **RPC** worker on launch, return it to **Standby** on unload, or switch to **Peer** mode for remote model loading with remote VRAM and `PP / TG` telemetry.
2. **External `Help` Notes Drawer:** Tabbed beside **`Code / YAML`**, displaying General and Engine-specific Markdown notes from `help.md` with **`Edit`** and live **`Reload`** buttons (see `help.example.md` for tag syntax):
   ```markdown
   <!-- @model: my-model-32b | @engine: general -->
   General notes shown across all engines for this model family.

   <!-- @model: my-model-32b | @engine: llama_cpp | @variant: fast -->
   Notes shown when engine is `llama_cpp` and Help Variant is `fast`.
   ```
3. **Companion Services (`Services (N/M)`):** Start and stop local sidecar apps (search, TTS, RAG, image tools) from a single compact header popover, with live localhost TCP polling or zero-spawn process-name detection (`check_process`). **Stop All** stops active services alongside the backend and frontend.
4. **Quick-Action Scripts & Optional `mcpo` Toggle:** Add one-click terminal buttons for updaters or maintenance scripts, and optionally toggle an `mcpo` MCP-to-OpenAPI proxy directly from the header.

---

## Building from Source

Requires Rust (Edition 2024 toolchain).

```bash
# Build Core edition
cargo build --release

# Build Plus edition
cargo build --release --features plus

# Run full verification suite
cargo clippy --no-default-features --all-targets -- -D warnings
cargo clippy --features plus --all-targets -- -D warnings
cargo test --no-default-features
cargo test --features plus
```

---

## Troubleshooting

- **Windows SmartScreen warning ("Unknown Publisher"):** Pre-built Windows binaries are not commercially code-signed. Verify your download against `SHA256SUMS.txt` on the [Releases](https://github.com/BaidDSB/ai-control-center/releases) page, then click **More info → Run anyway**.
- **Custom engine blocked before `llama-swap` launch:** Set default **Args** on the engine in **Setup → Engines** (or **Extra / Custom Flags** on the profile) with `{model}` and `{port}` or `{addr}`, e.g. `serve --model "{model}" --ctx {ctx} --addr {addr}`.
- **`GLIBC` version error on Linux:** Pre-built Linux binaries are compiled on **Ubuntu 24.04 LTS (`glibc 2.39`)**. Build from source on older distributions.
- **Copy / Paste inactive on Linux:** Install `wl-clipboard` (Wayland) or `xclip` / `xsel` (X11).
- **Blank window inside a Linux VM:** Enable **3D Graphics Acceleration** in VM settings, or launch with `LIBGL_ALWAYS_SOFTWARE=1 ./ai-control-center-core-v2.0.0`.
- **Closed console window:** Closing a floating console window never stops a running server; reopen it from the header at any time.

---

## License

Source-Available Freeware — **All Rights Reserved**. Source code is published for transparency and security inspection; you may use the compiled binaries or build from source for personal, non-commercial use. See [LICENSE](LICENSE) for full terms.

### Third-Party Fonts
Bundled under the **SIL Open Font License, Version 1.1**:
- **Inter** — Copyright The Inter Project Authors (`https://github.com/rsms/inter`)
- **JetBrains Mono** — Copyright The JetBrains Mono Project Authors (`https://github.com/JetBrains/JetBrainsMono`)