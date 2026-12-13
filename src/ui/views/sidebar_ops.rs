//! MODULE: src/ui/views/sidebar_ops.rs
//! OWNS: Edit-mode Model Group & Profile CRUD mutations and portable `.toml` export/import handlers.
//! DEPENDS_ON: app::{AppAction, AppState}, config, ui::kit::dialogs
//! INVARIANTS: Keeps at least 1 group and 1 profile per group; cleans deleted IDs from Routing Sets.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{ModelGroup, ModelProfile, PortableProfileBundle, make_unique_id};
use crate::ui::kit::{pick_toml_file, save_toml_file};
use std::fs;

pub(super) enum SidebarMutation {
    AddGroup,
    DeleteGroup(usize),
    MoveGroupUp(usize),
    MoveGroupDown(usize),
    AddProfile(usize),
    DuplicateProfile(usize, usize),
    DeleteProfile(usize, usize),
    MoveProfileUp(usize, usize),
    MoveProfileDown(usize, usize),
    ExportProfile(usize, usize),
    ImportProfile(usize),
}

pub(super) fn apply_sidebar_mutation(
    state: &mut AppState,
    m: SidebarMutation,
    actions: &mut Vec<AppAction>,
) {
    let existing_ids: Vec<String> = state
        .cfg
        .groups
        .iter()
        .flat_map(|g| g.profiles.iter().map(|p| p.id.clone()))
        .collect();
    let existing_refs: Vec<&str> = existing_ids.iter().map(String::as_str).collect();

    match m {
        SidebarMutation::AddGroup => {
            let new_id = make_unique_id("profile", existing_refs);
            state.cfg.groups.push(ModelGroup {
                title: format!("Model Group {}", state.cfg.groups.len() + 1),
                subtitle: String::new(),
                profiles: vec![ModelProfile {
                    id: new_id,
                    name: "New Profile".to_string(),
                    ..ModelProfile::default()
                }],
            });
            state.cfg.selected_group_idx = state.cfg.groups.len() - 1;
            state.cfg.selected_profile_idx = 0;
        }
        SidebarMutation::DeleteGroup(g) if state.cfg.groups.len() > 1 => {
            state.cfg.groups.remove(g);
            state.cfg.clamp_selections();
        }
        SidebarMutation::MoveGroupUp(g) if g > 0 => {
            state.cfg.groups.swap(g, g - 1);
            if state.cfg.selected_group_idx == g {
                state.cfg.selected_group_idx = g - 1;
            }
        }
        SidebarMutation::MoveGroupDown(g) if g + 1 < state.cfg.groups.len() => {
            state.cfg.groups.swap(g, g + 1);
            if state.cfg.selected_group_idx == g {
                state.cfg.selected_group_idx = g + 1;
            }
        }
        SidebarMutation::AddProfile(g) => {
            if let Some(grp) = state.cfg.groups.get_mut(g) {
                let id = make_unique_id("profile", existing_refs);
                grp.profiles.push(ModelProfile {
                    id,
                    name: format!("Profile {}", grp.profiles.len() + 1),
                    ..ModelProfile::default()
                });
                state.cfg.selected_group_idx = g;
                state.cfg.selected_profile_idx = grp.profiles.len() - 1;
            }
        }
        SidebarMutation::DuplicateProfile(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g)
                && let Some(mut copy) = grp.profiles.get(p).cloned()
            {
                copy.name = format!("{} (Copy)", copy.name);
                copy.id = make_unique_id(&copy.name, existing_refs);
                grp.profiles.insert(p + 1, copy);
                state.cfg.selected_group_idx = g;
                state.cfg.selected_profile_idx = p + 1;
            }
        }
        SidebarMutation::DeleteProfile(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g)
                && grp.profiles.len() > 1
            {
                let removed = grp.profiles.remove(p);
                for set in &mut state.cfg.routing_sets {
                    set.profile_ids.retain(|id| id != &removed.id);
                }
                state.cfg.clamp_selections();
            }
        }
        SidebarMutation::MoveProfileUp(g, p) if p > 0 => {
            if let Some(grp) = state.cfg.groups.get_mut(g) {
                grp.profiles.swap(p, p - 1);
                state.cfg.selected_profile_idx = p - 1;
            }
        }
        SidebarMutation::MoveProfileDown(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g)
                && p + 1 < grp.profiles.len()
            {
                grp.profiles.swap(p, p + 1);
                state.cfg.selected_profile_idx = p + 1;
            }
        }
        SidebarMutation::ExportProfile(g, p) => {
            if let Some(prof) = state.cfg.groups.get(g).and_then(|gr| gr.profiles.get(p))
                && let Ok(toml_str) = PortableProfileBundle::to_portable_toml(prof)
                && let Some(dest) =
                    save_toml_file("Export Portable Profile", &format!("{}.toml", prof.id), None)
            {
                match fs::write(&dest, toml_str) {
                    Ok(()) => actions.push(AppAction::SetStatus(format!(
                        "Exported portable profile to {}",
                        dest.display()
                    ))),
                    Err(e) => actions.push(AppAction::SetStatus(format!("Export failed: {e}"))),
                }
            }
        }
        SidebarMutation::ImportProfile(g) => {
            if let Some(src) = pick_toml_file("Import Portable Profile", None) {
                let scanned = state
                    .scanned_models
                    .get("gguf")
                    .cloned()
                    .unwrap_or_default();
                match fs::read_to_string(&src).and_then(|raw| {
                    PortableProfileBundle::from_portable_toml(&raw, &scanned, existing_refs)
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                }) {
                    Ok(prof) => {
                        if let Some(grp) = state.cfg.groups.get_mut(g) {
                            grp.profiles.push(prof);
                            state.cfg.selected_group_idx = g;
                            state.cfg.selected_profile_idx = grp.profiles.len() - 1;
                            actions.push(AppAction::SetStatus("Imported portable profile.".into()));
                        }
                    }
                    Err(e) => actions.push(AppAction::SetStatus(format!("Import failed: {e}"))),
                }
            }
        }
        _ => {}
    }
}