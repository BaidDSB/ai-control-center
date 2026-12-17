//! MODULE: src/app/mod.rs
//! OWNS: Unidirectional application state, `AppAction` command enum, dispatcher, and worker tick exports.
//! DEPENDS_ON: app::{actions, reduce_lan, reduce_launch, reduce_services, reduce_ui, state, state_ops, tick}
//! INVARIANTS: Zero `egui` imports; all state mutations flow through `dispatch_action` or `tick_workers`.
//! TESTS: tests/app_tests.rs

mod actions;
mod reduce_lan;
mod reduce_launch;
mod reduce_services;
mod reduce_ui;
mod state;
mod state_ops;
mod tick;

pub use actions::{AppAction, AppPage, CodePreviewScope, RightDrawerTab};
pub use state::{AppState, VRAM_HISTORY_CAP};
pub use tick::tick_workers;

/// Dispatches one UI or tray `AppAction` into its focused domain reducer.
pub fn dispatch_action(state: &mut AppState, action: AppAction) {
    match action {
        AppAction::SetPage(_)
        | AppAction::ToggleNav
        | AppAction::CloseNav
        | AppAction::ToggleEditMode
        | AppAction::ToggleDrawer
        | AppAction::SetDrawerTab(_)
        | AppAction::SetCodeScope(_)
        | AppAction::ToggleEngineConsole
        | AppAction::ToggleFrontendConsole
        | AppAction::ToggleErrorLog
        | AppAction::ClearErrors
        | AppAction::SetDeckRatio(_)
        | AppAction::ResetDeckRatio
        | AppAction::ToggleShowAllOptions
        | AppAction::SelectRoutingSet(_)
        | AppAction::SelectGroup(_)
        | AppAction::SelectProfile { .. }
        | AppAction::PromoteSessionFirst { .. }
        | AppAction::ResetSessionFirst(_)
        | AppAction::SetUiStyle(_) | AppAction::SetTheme(_)
        | AppAction::FollowSystemTheme
        | AppAction::SetThemeAccent { .. }
        | AppAction::SetAutoUnload { .. }
        | AppAction::ProbeRpcOnce
        | AppAction::ProbeEngineVersion { .. }
        | AppAction::RescanModels
        | AppAction::ReloadHelp
        | AppAction::SetStatus(_) => reduce_ui::handle_ui_action(state, action),

        AppAction::SaveConfig
        | AppAction::ReloadSchemas
        | AppAction::ResetSchemas
        | AppAction::LaunchActiveSet
        | AppAction::LaunchSelectedProfile
        | AppAction::UnloadBackend
        | AppAction::SoftUnloadSwap
        | AppAction::StopAll => reduce_launch::handle_launch_action(state, action),

        AppAction::ToggleFrontend
        | AppAction::ToggleMcpo
        | AppAction::ToggleCompanion(_)
        | AppAction::RunQuickScript(_)
        | AppAction::OpenFrontendBrowser
        | AppAction::OpenSwapUi
        | AppAction::SyncOpenCode
        | AppAction::UnsyncOpenCode => reduce_services::handle_service_action(state, action),

        AppAction::LanSetStandby
        | AppAction::LanSetPeer(_)
        | AppAction::LanSetRpc(_)
        | AppAction::LanPeerLoad(_)
        | AppAction::LanTestDualPort
        | AppAction::LanForceUnlock => reduce_lan::handle_lan_action(state, action),
    }
}