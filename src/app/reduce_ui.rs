//! MODULE: src/app/reduce_ui.rs
//! OWNS: Reducer handling navigation, selection, session `1st` overrides, theme/timer prefs, and probes.
//! DEPENDS_ON: app::{actions, state}, workers::ProbeCmd
//! INVARIANTS: Never blocks the UI thread; never probes RPC while an active RPC backend is running.
//! TESTS: tests/app_tests.rs

use super::actions::AppAction;
use super::state::AppState;
use crate::workers::ProbeCmd;
use std::path::Path;

pub(super) fn handle_ui_action(state: &mut AppState, action: AppAction) {
    match action {
        AppAction::SetPage(page) => {
            state.page = page;
        }
        AppAction::ToggleNav => {
            state.nav_open = !state.nav_open;
        }
        AppAction::CloseNav => {
            state.nav_open = false;
        }
        AppAction::ToggleEditMode => {
            state.edit_mode = !state.edit_mode;
        }
        AppAction::ToggleDrawer => {
            state.drawer_open = !state.drawer_open;
        }
        AppAction::SetDrawerTab(tab) => {
            state.drawer_tab = tab;
            state.drawer_open = true;
        }
        AppAction::SetCodeScope(scope) => {
            state.code_scope = scope;
        }
        AppAction::ToggleEngineConsole => {
            state.show_engine_console = !state.show_engine_console;
        }
        AppAction::ToggleFrontendConsole => {
            state.show_frontend_console = !state.show_frontend_console;
        }
        AppAction::ToggleErrorLog => {
            state.show_error_log = !state.show_error_log;
        }
        AppAction::ClearErrors => {
            state.process.error_logs.clear();
        }
        AppAction::SetDeckRatio(r) => {
            let clamped = r.clamp(0.18, 0.58);
            if state.edit_mode {
                state.deck_ratio_edit = clamped;
            } else {
                state.deck_ratio_daily = clamped;
            }
        }
        AppAction::ResetDeckRatio => {
            if state.edit_mode {
                state.deck_ratio_edit = 0.42;
            } else {
                state.deck_ratio_daily = 0.34;
            }
        }
        AppAction::ToggleShowAllOptions => {
            state.show_all_options = !state.show_all_options;
        }
        AppAction::SetStatus(msg) => {
            state.status_msg = msg;
        }
        AppAction::SelectRoutingSet(idx) => {
            if idx < state.cfg.routing_sets.len() {
                state.cfg.selected_set_idx = idx;
            }
        }
        AppAction::SelectGroup(idx) => {
            if idx < state.cfg.groups.len() {
                state.cfg.selected_group_idx = idx;
                state.cfg.selected_profile_idx = 0;
                if let Some(rel) = state
                    .selected_profile()
                    .map(|p| p.model_rel_path.clone())
                {
                    state.ensure_gguf_probed(&rel);
                }
            }
        }
        AppAction::SelectProfile {
            group_idx,
            profile_idx,
        } => {
            if let Some(grp) = state.cfg.groups.get(group_idx)
                && profile_idx < grp.profiles.len()
            {
                state.cfg.selected_group_idx = group_idx;
                state.cfg.selected_profile_idx = profile_idx;
                let rel = grp.profiles[profile_idx].model_rel_path.clone();
                state.ensure_gguf_probed(&rel);
            }
        }
        AppAction::PromoteSessionFirst { set_id, profile_id } => {
            state.session_initial_pid.insert(set_id, profile_id);
            state.status_msg = "Updated session 1st startup model override.".to_string();
        }
        AppAction::ResetSessionFirst(set_id) => {
            state.session_initial_pid.remove(&set_id);
            state.status_msg = "Reset session 1st startup model to saved default.".to_string();
        }
        AppAction::SetUiStyle(style) => {
            state.cfg.ui.ui_style = style;
            state.status_msg = format!("Switched UI style to {}.", style.label());
        }
        AppAction::SetTheme(mode) => {
            state.cfg.ui.theme_mode = mode;
            state.cfg.ui.theme_user_selected = true;
        }
        AppAction::FollowSystemTheme => {
            state.cfg.ui.theme_user_selected = false;
        }
        AppAction::SetThemeAccent { mode, rgb } => {
            state.cfg.ui.set_accent_for(mode, rgb);
        }
        AppAction::SetAutoUnload { enabled, seconds } => {
            state.cfg.ui.auto_unload_enabled = enabled;
            state.cfg.ui.auto_unload_seconds = seconds.min(86_400);
        }
        AppAction::ProbeRpcOnce => {
            if state.should_lock_secondary_rpc() {
                state.status_msg =
                    "RPC is Active - skipping probe to avoid interrupting ggml-rpc-server."
                        .to_string();
                return;
            }
            if let Some(ep) = state.cfg.secondary.rpc_endpoint() {
                state.rpc_online = None;
                state.probe.send(ProbeCmd::ProbeRpcOnce { endpoint: ep });
                state.status_msg = "Probing Secondary RPC endpoint...".to_string();
            } else {
                state.status_msg = "Secondary RPC endpoint is not configured.".to_string();
            }
        }
        AppAction::ProbeEngineVersion {
            family_id,
            version_id,
        } => {
            if let Some(fam) = state.cfg.find_engine_family(&family_id)
                && let Some(ver) = fam.find_version(&version_id)
            {
                let dir = if ver.dir_path.trim().is_empty() {
                    state.cfg.paths.engines_dir.trim()
                } else {
                    ver.dir_path.trim()
                };
                let exe_path = if Path::new(&ver.exe_name).is_absolute() {
                    Path::new(&ver.exe_name).to_path_buf()
                } else {
                    Path::new(dir).join(&ver.exe_name)
                };
                state.probe.send(ProbeCmd::ProbeEngine {
                    family_id,
                    version_id,
                    exe_path,
                });
                state.status_msg = "Probing engine flags in background...".to_string();
            }
        }
        AppAction::RescanModels => {
            state.gguf_cache.clear();
            state.gguf_pending.clear();
            state.trigger_initial_scans();
            state.status_msg = "Rescanning model directories...".to_string();
        }
        AppAction::ReloadHelp => {
            state.reload_help_map();
            state.status_msg = format!("Reloaded help.md ({} sections).", state.help_map.len());
        }
        _ => {}
    }
}