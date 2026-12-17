//! MODULE: src/ui/views/sidebar_ops.rs
//! OWNS: Edit-mode Model Group & Profile CRUD mutations, Routing Set linking & portable `.toml` export/import.
//! DEPENDS_ON: app::{AppAction, AppState}, config, ui::kit::dialogs
//! INVARIANTS: Keeps at least 1 group and 1 profile per group; cleans deleted IDs from Routing Sets.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{ModelGroup, ModelProfile, PortableProfileBundle, make_unique_id};
use crate::ui::kit::{pick_toml_file, save_toml_file};
use std::fs;

pub(super) enum SidebarMutation {
    AddGroup(String),
    DeleteGroup(usize),
    MoveGroupUp(usize),
    MoveGroupDown(usize),
    AddProfile(usize, String),
    DuplicateProfile(usize, usize),
    DeleteProfile(usize, usize),
    MoveProfileUp(usize, usize),
    MoveProfileDown(usize, usize),
    ToggleLinkInSet(String),
    ExportProfile(usize, usize),
    ImportProfile(usize),
}

pub(super) fn apply_sidebar_mutation(state: &mut AppState, m: SidebarMutation, actions: &mut Vec<AppAction>) {
    let existing_ids: Vec<String> = state.cfg.groups.iter().flat_map(|g| g.profiles.iter().map(|p| p.id.clone())).collect();
    let existing_refs: Vec<&str> = existing_ids.iter().map(String::as_str).collect();

    match m {
        SidebarMutation::AddGroup(raw_title) => {
            let title = if raw_title.trim().is_empty() { format!("Model Group {}", state.cfg.groups.len() + 1) } else { raw_title.trim().to_string() };
            let new_id = make_unique_id(&title, existing_refs);
            state.cfg.groups.push(ModelGroup {
                title,
                subtitle: "Custom GGUF Family".to_string(),
                profiles: vec![ModelProfile { id: new_id, name: "Default".to_string(), ..ModelProfile::default() }],
            });
            state.cfg.selected_group_idx = state.cfg.groups.len() - 1;
            state.cfg.selected_profile_idx = 0;
            actions.push(AppAction::SaveConfig);
        }
        SidebarMutation::DeleteGroup(g) if state.cfg.groups.len() > 1 => {
            let removed = state.cfg.groups.remove(g);
            let rids: Vec<String> = removed.profiles.iter().map(|p| p.id.clone()).collect();
            for s in &mut state.cfg.routing_sets { s.profile_ids.retain(|id| !rids.contains(id)); }
            state.cfg.clamp_selections();
            actions.push(AppAction::SaveConfig);
        }
        SidebarMutation::MoveGroupUp(g) if g > 0 => {
            state.cfg.groups.swap(g, g - 1);
            if state.cfg.selected_group_idx == g { state.cfg.selected_group_idx = g - 1; } else if state.cfg.selected_group_idx == g - 1 { state.cfg.selected_group_idx = g; }
            actions.push(AppAction::SaveConfig);
        }
        SidebarMutation::MoveGroupDown(g) if g + 1 < state.cfg.groups.len() => {
            state.cfg.groups.swap(g, g + 1);
            if state.cfg.selected_group_idx == g { state.cfg.selected_group_idx = g + 1; } else if state.cfg.selected_group_idx == g + 1 { state.cfg.selected_group_idx = g; }
            actions.push(AppAction::SaveConfig);
        }
        SidebarMutation::AddProfile(g, raw_name) => {
            if let Some(grp) = state.cfg.groups.get_mut(g) {
                let pname = if raw_name.trim().is_empty() { format!("Profile {}", grp.profiles.len() + 1) } else { raw_name.trim().to_string() };
                let seed = format!("{}-{pname}", grp.title);
                let mut base = grp.profiles.get(state.cfg.selected_profile_idx).cloned().unwrap_or_default();
                base.id = make_unique_id(&seed, existing_refs);
                base.name = pname;
                grp.profiles.push(base);
                state.cfg.selected_group_idx = g;
                state.cfg.selected_profile_idx = grp.profiles.len() - 1;
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::DuplicateProfile(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g) && let Some(mut copy) = grp.profiles.get(p).cloned() {
                copy.name = format!("{} (Copy)", copy.name);
                copy.id = make_unique_id(&copy.name, existing_refs);
                grp.profiles.insert(p + 1, copy);
                state.cfg.selected_group_idx = g;
                state.cfg.selected_profile_idx = p + 1;
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::DeleteProfile(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g) && grp.profiles.len() > 1 {
                let removed = grp.profiles.remove(p);
                for set in &mut state.cfg.routing_sets { set.profile_ids.retain(|id| id != &removed.id); }
                state.cfg.clamp_selections();
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::MoveProfileUp(g, p) if p > 0 => {
            if let Some(grp) = state.cfg.groups.get_mut(g) {
                grp.profiles.swap(p, p - 1);
                if state.cfg.selected_group_idx == g { state.cfg.selected_profile_idx = p - 1; }
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::MoveProfileDown(g, p) => {
            if let Some(grp) = state.cfg.groups.get_mut(g) && p + 1 < grp.profiles.len() {
                grp.profiles.swap(p, p + 1);
                if state.cfg.selected_group_idx == g { state.cfg.selected_profile_idx = p + 1; }
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::ToggleLinkInSet(pid) => {
            if let Some(set) = state.cfg.routing_sets.get_mut(state.cfg.selected_set_idx) {
                if let Some(pos) = set.profile_ids.iter().position(|x| x == &pid) { set.profile_ids.remove(pos); } else { set.profile_ids.push(pid); }
                actions.push(AppAction::SaveConfig);
            }
        }
        SidebarMutation::ExportProfile(g, p) => {
            if let Some(prof) = state.cfg.groups.get(g).and_then(|gr| gr.profiles.get(p))
                && let Ok(toml_str) = PortableProfileBundle::to_portable_toml(prof)
                && let Some(dest) = save_toml_file("Export Portable Profile", &format!("{}.toml", prof.id), None)
            {
                match fs::write(&dest, toml_str) {
                    Ok(()) => actions.push(AppAction::SetStatus(format!("Exported profile to {}", dest.display()))),
                    Err(e) => actions.push(AppAction::SetStatus(format!("Export failed: {e}"))),
                }
            }
        }
        SidebarMutation::ImportProfile(g) => {
            if let Some(src) = pick_toml_file("Import Portable Profile", None) {
                let scanned = state.scanned_models.get("gguf").cloned().unwrap_or_default();
                match fs::read_to_string(&src).and_then(|raw| {
                    PortableProfileBundle::from_portable_toml(&raw, &scanned, existing_refs)
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                }) {
                    Ok(prof) => if let Some(grp) = state.cfg.groups.get_mut(g) {
                        grp.profiles.push(prof);
                        state.cfg.selected_group_idx = g;
                        state.cfg.selected_profile_idx = grp.profiles.len() - 1;
                        actions.push(AppAction::SaveConfig);
                    },
                    Err(e) => actions.push(AppAction::SetStatus(format!("Import failed: {e}"))),
                }
            }
        }
        _ => {}
    }
}