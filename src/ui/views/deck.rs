//! MODULE: src/ui/views/deck.rs
//! OWNS: Top Routing Set deck (set tabs, mode switch, linked model chips, session 1st & OpenCode sync).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit
//! INVARIANTS: Clicking a chip selects its profile; right-click or `1st` sets session startup override.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{RoutingMode, RoutingSet, make_unique_id};
use crate::ui::kit::{
    ChipSpec, MiniIcon, Palette, capsule_switch, elevated_card_frame, linked_model_chip,
    mini_icon_button, pill_badge, rgb_to_color32, segmented_control, strip_button,
};
use eframe::egui::{self, RichText, Ui};

/// Renders the Routing Set deck at the top of the workspace.
pub fn draw_routing_deck(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    elevated_card_frame(pal).show(ui, |ui| {
        // Row 1: Routing Set tabs + OpenCode Sync + Edit Set buttons
        draw_set_tabs_row(ui, state, pal, actions);
        ui.add_space(6.0);

        let set_idx = state.cfg.selected_set_idx;
        if set_idx >= state.cfg.routing_sets.len() {
            return;
        }

        // Row 2: Routing Mode + No Autoload + Collision Warnings + Edit Set Name
        draw_set_controls_row(ui, state, set_idx, pal, actions);
        ui.add_space(6.0);

        // Row 3: Linked Model Chips (with 1st badge, loaded indicator, & Edit-mode add/remove/reorder)
        draw_linked_chips_row(ui, state, set_idx, pal, actions);
    });
}

fn draw_set_tabs_row(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            RichText::new("Routing Sets")
                .size(12.0)
                .strong()
                .color(pal.text_secondary),
        );

        let cur = state.cfg.selected_set_idx;
        let sets_snapshot: Vec<(usize, String)> = state
            .cfg
            .routing_sets
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.name.clone()))
            .collect();

        for (idx, name) in sets_snapshot {
            if strip_button(ui, pal, &name, idx == cur).clicked() {
                actions.push(AppAction::SelectRoutingSet(idx));
            }
        }

        if state.edit_mode {
            if mini_icon_button(ui, pal, MiniIcon::Plus, "Create new Routing Set", false).clicked()
            {
                let ids: Vec<String> = state.cfg.routing_sets.iter().map(|s| s.id.clone()).collect();
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                let new_id = make_unique_id("set", refs);
                state.cfg.routing_sets.push(RoutingSet {
                    id: new_id,
                    name: format!("Set {}", state.cfg.routing_sets.len() + 1),
                    profile_ids: Vec::new(),
                    ..RoutingSet::default()
                });
                state.cfg.selected_set_idx = state.cfg.routing_sets.len() - 1;
            }
            if state.cfg.routing_sets.len() > 1
                && mini_icon_button(ui, pal, MiniIcon::Trash, "Delete active Routing Set", true)
                    .clicked()
            {
                state.cfg.routing_sets.remove(cur);
                state.cfg.clamp_selections();
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if strip_button(ui, pal, "Unsync OC", false)
                .on_hover_text("Remove this Routing Set from opencode.json")
                .clicked()
            {
                actions.push(AppAction::UnsyncOpenCode);
            }
            if strip_button(ui, pal, "Sync OpenCode", false)
                .on_hover_text("Write this Routing Set into opencode.json in exact UI order")
                .clicked()
            {
                actions.push(AppAction::SyncOpenCode);
            }
        });
    });
}

fn draw_set_controls_row(
    ui: &mut Ui,
    state: &mut AppState,
    set_idx: usize,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let set_id = state.cfg.routing_sets[set_idx].id.clone();
    let has_session_ov = state.session_initial_pid.contains_key(&set_id);
    let warnings = state
        .cfg
        .detect_rpc_peer_collisions(&state.cfg.routing_sets[set_idx]);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        if state.edit_mode {
            ui.label(RichText::new("Name:").size(11.5).color(pal.text_muted));
            ui.add(
                egui::TextEdit::singleline(&mut state.cfg.routing_sets[set_idx].name)
                    .desired_width(130.0),
            );
        }

        let mode_items = [
            (RoutingMode::LlamaSwap, "llama-swap"),
            (RoutingMode::LlamaIni, "models.ini"),
        ];
        segmented_control(
            ui,
            pal,
            &mut state.cfg.routing_sets[set_idx].mode,
            &mode_items,
        );

        ui.label(RichText::new("No Autoload").size(11.5).color(pal.text_secondary));
        capsule_switch(
            ui,
            pal,
            &mut state.cfg.routing_sets[set_idx].no_models_autoload,
        )
        .on_hover_text("Start router with 0 MB VRAM until first API request");

        if has_session_ov
            && strip_button(ui, pal, "Reset 1st", false)
                .on_hover_text("Reset session 1st startup override back to saved default")
                .clicked()
        {
            actions.push(AppAction::ResetSessionFirst(set_id));
        }

        let peer_cnt = state.cfg.routing_sets[set_idx]
            .peers
            .iter()
            .filter(|p| p.enabled)
            .count();
        if peer_cnt > 0 {
            pill_badge(ui, pal, &format!("{peer_cnt} Peer(s)"), pal.info);
        }
        let grp_cnt = state.cfg.routing_sets[set_idx].concurrent_groups.len();
        if grp_cnt > 0 {
            pill_badge(ui, pal, &format!("{grp_cnt} Group(s)"), pal.accent);
        }
        for w in &warnings {
            pill_badge(ui, pal, "RPC/Peer Conflict", pal.danger);
            ui.label(RichText::new(w).size(11.0).color(pal.danger));
        }
    });
}

fn draw_linked_chips_row(
    ui: &mut Ui,
    state: &mut AppState,
    set_idx: usize,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let set_id = state.cfg.routing_sets[set_idx].id.clone();
    let session_ov = state.session_initial_pid.get(&set_id).cloned();
    let effective_first = state.cfg.routing_sets[set_idx]
        .effective_initial_pid(session_ov.as_deref())
        .map(String::from);

    let active_sel_pid = state.selected_profile().map(|p| p.id.clone());
    let loaded_models: Vec<String> = state
        .swap_running
        .as_ref()
        .map(|list| list.iter().map(|m| m.model.clone()).collect())
        .unwrap_or_default();

    let pids = state.cfg.routing_sets[set_idx].profile_ids.clone();
    let mut remove_slot: Option<usize> = None;
    let mut swap_left: Option<usize> = None;
    let mut add_selected = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);

        if pids.is_empty() {
            ui.label(
                RichText::new("No profiles linked yet. Enable Edit Mode to link the selected profile.")
                    .size(11.5)
                    .color(pal.text_muted),
            );
        }

        for (slot_idx, pid) in pids.iter().enumerate() {
            let Some((g_idx, p_idx, label, swap_key, eng_col)) = find_profile_chip_info(state, pid)
            else {
                continue;
            };
            let is_first = effective_first.as_deref() == Some(pid.as_str());
            let is_selected = active_sel_pid.as_deref() == Some(pid.as_str());
            let is_loaded = loaded_models
                .iter()
                .any(|m| m.eq_ignore_ascii_case(&swap_key));

            let resp = linked_model_chip(
                ui,
                pal,
                &ChipSpec {
                    label: &label,
                    engine_color: eng_col,
                    is_first,
                    is_selected,
                    is_loaded,
                },
            )
            .on_hover_text("Click: inspect profile | Right-click: set as session 1st startup model");

            if resp.clicked() {
                actions.push(AppAction::SelectProfile {
                    group_idx: g_idx,
                    profile_idx: p_idx,
                });
            }
            if resp.secondary_clicked() {
                actions.push(AppAction::PromoteSessionFirst {
                    set_id: set_id.clone(),
                    profile_id: pid.clone(),
                });
            }

            if state.edit_mode {
                if slot_idx > 0
                    && mini_icon_button(ui, pal, MiniIcon::Up, "Move slot earlier", false).clicked()
                {
                    swap_left = Some(slot_idx);
                }
                if mini_icon_button(ui, pal, MiniIcon::Close, "Unlink profile from set", true)
                    .clicked()
                {
                    remove_slot = Some(slot_idx);
                }
            }
        }

        if state.edit_mode
            && let Some(sel_id) = active_sel_pid.as_deref()
            && !pids.iter().any(|p| p == sel_id)
            && strip_button(ui, pal, "+ Link Selected", false).clicked()
        {
            add_selected = true;
        }
    });

    if let Some(idx) = swap_left {
        state.cfg.routing_sets[set_idx]
            .profile_ids
            .swap(idx, idx - 1);
    }
    if let Some(idx) = remove_slot {
        state.cfg.routing_sets[set_idx].profile_ids.remove(idx);
    }
    if add_selected
        && let Some(sel_id) = active_sel_pid
    {
        state.cfg.routing_sets[set_idx].profile_ids.push(sel_id);
    }
}

fn find_profile_chip_info(
    state: &AppState,
    pid: &str,
) -> Option<(usize, usize, String, String, egui::Color32)> {
    for (g_idx, grp) in state.cfg.groups.iter().enumerate() {
        for (p_idx, prof) in grp.profiles.iter().enumerate() {
            if prof.id == pid {
                let col = state
                    .cfg
                    .find_engine_family(&prof.engine_family_id)
                    .map(|f| rgb_to_color32(f.color_rgb))
                    .unwrap_or(egui::Color32::from_rgb(59, 130, 246));
                let label = if prof.name.trim().is_empty() {
                    prof.id.clone()
                } else {
                    prof.name.clone()
                };
                return Some((g_idx, p_idx, label, prof.swap_model_id(), col));
            }
        }
    }
    None
}