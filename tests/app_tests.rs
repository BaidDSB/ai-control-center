use ai_control_center::AppPatch;
use ai_control_center::app::{
    AppAction, AppPage, AppState, dispatch_action, tick_workers,
};
use ai_control_center::config::ThemeMode;
use std::fs;
use std::path::PathBuf;

fn temp_app_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("acc_v2_app_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

#[test]
fn app_state_dispatches_ui_theme_timer_save_and_stop_all_cleanly() {
    let dir = temp_app_dir("actions");
    let mut state = AppState::init(AppPatch::default(), dir.clone(), None);
    assert!(!state.has_unsaved_changes());

    // Navigation & stealth edit mode
    dispatch_action(&mut state, AppAction::SetPage(AppPage::SetupEngines));
    assert_eq!(state.page, AppPage::SetupEngines);
    dispatch_action(&mut state, AppAction::ToggleEditMode);
    assert!(state.edit_mode);

    // Theme + per-theme accent + global auto-unload timer mark config dirty
    dispatch_action(&mut state, AppAction::SetTheme(ThemeMode::WarmLight));
    dispatch_action(
        &mut state,
        AppAction::SetThemeAccent {
            mode: ThemeMode::WarmLight,
            rgb: [12, 34, 56],
        },
    );
    dispatch_action(
        &mut state,
        AppAction::SetAutoUnload {
            enabled: true,
            seconds: 900,
        },
    );
    assert!(state.has_unsaved_changes());

    // SaveConfig persists config.toml and clears dirty flag
    dispatch_action(&mut state, AppAction::SaveConfig);
    assert!(!state.has_unsaved_changes());
    assert!(dir.join("config.toml").is_file());

    // Session 1st override stays ephemeral (does not dirty saved config)
    dispatch_action(
        &mut state,
        AppAction::PromoteSessionFirst {
            set_id: "default-set".to_string(),
            profile_id: "default-profile".to_string(),
        },
    );
    assert!(!state.has_unsaved_changes());
    assert_eq!(
        state.session_initial_pid.get("default-set").map(String::as_str),
        Some("default-profile")
    );
    dispatch_action(&mut state, AppAction::ResetSessionFirst("default-set".to_string()));
    assert!(!state.session_initial_pid.contains_key("default-set"));

    // Stop All closes both floating console windows cleanly
    dispatch_action(&mut state, AppAction::ToggleEngineConsole);
    dispatch_action(&mut state, AppAction::ToggleFrontendConsole);
    assert!(state.show_engine_console && state.show_frontend_console);
    dispatch_action(&mut state, AppAction::StopAll);
    assert!(!state.show_engine_console && !state.show_frontend_console);

    // Non-blocking worker pump runs cleanly headlessly
    tick_workers(&mut state);

    let _ = fs::remove_dir_all(&dir);
}