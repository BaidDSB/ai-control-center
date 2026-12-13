//! MODULE: src/app/actions.rs
//! OWNS: Unidirectional `AppAction` command enum and navigation/drawer view mode enums.
//! DEPENDS_ON: config::{RpcBackendKind, ThemeMode}
//! INVARIANTS: Pure data enum; UI views push actions into `Vec<AppAction>` instead of mutating state directly.
//! TESTS: tests/app_tests.rs

use crate::config::{RpcBackendKind, ThemeMode, UiStyle};

/// Top-level workspace pages selectable from the collapsible Hamburger drawer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AppPage {
    #[default]
    Dashboard,
    SetupPaths,
    SetupEngines,
    SetupLan,
    Appearance,
}

/// Active tab inside the collapsible right drawer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RightDrawerTab {
    #[default]
    CodeYaml,
    Help,
}

/// Scope shown inside the `Code / YAML` drawer tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CodePreviewScope {
    #[default]
    ProfileCli,
    RoutingSet,
}

/// Single command bus covering every UI click, shortcut, and tray command.
#[derive(Debug, Clone, PartialEq)]
pub enum AppAction {
    // --- Navigation & Layout ---
    SetPage(AppPage),
    ToggleNav,
    CloseNav,
    ToggleEditMode,
    ToggleDrawer,
    SetDrawerTab(RightDrawerTab),
    SetCodeScope(CodePreviewScope),
    ToggleEngineConsole,
    ToggleFrontendConsole,
    ToggleErrorLog,
    ClearErrors,
    SetDeckRatio(f32),
    ResetDeckRatio,
    ToggleShowAllOptions,
    SetStatus(String),

    // --- Selection & Session Preload ---
    SelectRoutingSet(usize),
    SelectGroup(usize),
    SelectProfile { group_idx: usize, profile_idx: usize },
    PromoteSessionFirst { set_id: String, profile_id: String },
    ResetSessionFirst(String),

    // --- Theme & Global Timer ---
    SetUiStyle(UiStyle),
    SetTheme(ThemeMode),
    FollowSystemTheme,
    SetThemeAccent { mode: ThemeMode, rgb: [u8; 3] },
    SetAutoUnload { enabled: bool, seconds: u32 },

    // --- Persistence, Schemas & Integrations ---
    SaveConfig,
    ReloadSchemas,
    ResetSchemas,
    SyncOpenCode,
    UnsyncOpenCode,
    ReloadHelp,

    // --- Launches, Services & Controls ---
    LaunchActiveSet,
    LaunchSelectedProfile,
    UnloadBackend,
    SoftUnloadSwap,
    ToggleFrontend,
    ToggleMcpo,
    ToggleCompanion(usize),
    RunQuickScript(usize),
    StopAll,
    OpenFrontendBrowser,
    OpenSwapUi,

    // --- Async Probes ---
    ProbeRpcOnce,
    ProbeEngineVersion { family_id: String, version_id: String },
    RescanModels,

    // --- Plus LAN Orchestration ---
    LanSetStandby,
    LanSetPeer(Option<String>),
    LanSetRpc(RpcBackendKind),
    LanPeerLoad(String),
    LanTestDualPort,
    LanForceUnlock,
}