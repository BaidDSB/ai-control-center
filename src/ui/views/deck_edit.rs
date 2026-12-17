//! MODULE: src/ui/views/deck_edit.rs
//! OWNS: Edit-Mode Routing Set details, Remote `peers:` (+ From Secondary), and Concurrent `groups:` editors.
//! DEPENDS_ON: app::{AppAction, AppState}, config::{RoutingMode, SwapGroup, SwapPeer}, eframe::egui, ui::kit
//! INVARIANTS: Shown strictly in Edit Mode; never writes directly to disk (emits `AppAction::SaveConfig`).
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{RoutingMode, SwapGroup, SwapPeer};
use crate::ui::kit::{
    MiniIcon, Palette, capsule_switch, capsule_toggle_labeled, mini_icon_button,
    recessed_card_frame, section_disclosure, strip_button,
};
use eframe::egui::{self, RichText, Ui};

pub(super) fn draw_edit_set_details(
    ui: &mut Ui,
    state: &mut AppState,
    set_idx: usize,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.add_space(4.0);
    {
        let set = &mut state.cfg.routing_sets[set_idx];
        ui.horizontal_wrapped(|ui| {
            ui.label("Name:");
            ui.add(egui::TextEdit::singleline(&mut set.name).desired_width(145.0));
            ui.label("Router:");
            egui::ComboBox::from_id_salt("cc_v19_active_set_mode")
                .selected_text(if set.mode == RoutingMode::LlamaIni { "models.ini" } else { "llama-swap" })
                .width(96.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut set.mode, RoutingMode::LlamaSwap, "llama-swap (Multi-Engine)");
                    ui.selectable_value(&mut set.mode, RoutingMode::LlamaIni, "llama.cpp models.ini");
                });
            if set.mode == RoutingMode::LlamaIni {
                capsule_toggle_labeled(ui, pal, &mut set.no_models_autoload, "No Autoload");
            }
            ui.label("Desc:");
            ui.add(egui::TextEdit::singleline(&mut set.description).desired_width(220.0));
        });
    }

    if state.cfg.routing_sets[set_idx].mode != RoutingMode::LlamaSwap {
        return;
    }

    ui.add_space(4.0);
    draw_peers_editor(ui, state, set_idx, pal, actions);
    draw_groups_editor(ui, state, set_idx, pal, actions);
}

fn draw_peers_editor(ui: &mut Ui, state: &mut AppState, set_idx: usize, pal: &Palette, actions: &mut Vec<AppAction>) {
    let sec_host = state.cfg.secondary.host.trim().to_string();
    let sec_port = state.cfg.secondary.peer_port;
    let sec_lbl = if state.cfg.secondary.label.trim().is_empty() {
        "Secondary Node".to_string()
    } else {
        state.cfg.secondary.label.trim().to_string()
    };
    let peer_cnt = state.cfg.routing_sets[set_idx].peers.len();
    let badge = (peer_cnt > 0).then(|| peer_cnt.to_string());
    let mut changed = false;

    section_disclosure(ui, pal, "deck_edit_peers", "Remote Peers (llama-swap peers:)", badge.as_deref(), false, |ui| {
        let peers = &mut state.cfg.routing_sets[set_idx].peers;
        ui.horizontal_wrapped(|ui| {
            if strip_button(ui, pal, "+ Add Peer", false).clicked() {
                peers.push(SwapPeer {
                    enabled: true,
                    name: format!("peer-{}", peers.len() + 1),
                    proxy: "http://127.0.0.1:8081".to_string(),
                    ..SwapPeer::default()
                });
                changed = true;
            }
            if !sec_host.is_empty() && sec_port > 0
                && strip_button(ui, pal, &format!("+ From {sec_lbl}"), false)
                    .on_hover_text("Create a peer entry targeting the configured Secondary Node")
                    .clicked()
            {
                peers.push(SwapPeer {
                    enabled: true,
                    name: sec_lbl.clone(),
                    proxy: format!("http://{sec_host}:{sec_port}"),
                    ..SwapPeer::default()
                });
                changed = true;
            }
        });
        let mut del_idx: Option<usize> = None;
        for (idx, peer) in peers.iter_mut().enumerate() {
            ui.add_space(3.0);
            recessed_card_frame(pal).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if capsule_switch(ui, pal, &mut peer.enabled).changed() { changed = true; }
                    ui.label(RichText::new("Name:").size(10.5).color(pal.text_muted));
                    ui.add(egui::TextEdit::singleline(&mut peer.name).desired_width(110.0));
                    ui.label(RichText::new("Proxy:").size(10.5).color(pal.text_muted));
                    ui.add(egui::TextEdit::singleline(&mut peer.proxy).hint_text("http://host:8080").desired_width(175.0));
                    ui.label(RichText::new("API Key:").size(10.5).color(pal.text_muted));
                    ui.add(egui::TextEdit::singleline(&mut peer.api_key).hint_text("optional").desired_width(95.0));
                    if mini_icon_button(ui, pal, MiniIcon::Trash, "Delete peer", true).clicked() { del_idx = Some(idx); }
                });
                let mut models_csv = peer.models.join(", ");
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Models (comma-sep):").size(10.5).color(pal.text_muted));
                    if ui.add(egui::TextEdit::singleline(&mut models_csv).hint_text("alias-1, alias-2").desired_width(280.0)).changed() {
                        peer.models = models_csv.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
                    }
                });
            });
        }
        if let Some(i) = del_idx { peers.remove(i); changed = true; }
    });
    if changed { actions.push(AppAction::SaveConfig); }
}

fn draw_groups_editor(ui: &mut Ui, state: &mut AppState, set_idx: usize, pal: &Palette, actions: &mut Vec<AppAction>) {
    let linked_choices: Vec<(String, String)> = state.cfg.routing_sets[set_idx]
        .profile_ids
        .iter()
        .filter_map(|pid| state.cfg.find_profile(pid).map(|p| (p.id.clone(), p.swap_model_id())))
        .collect();
    let grp_cnt = state.cfg.routing_sets[set_idx].concurrent_groups.len();
    let badge = (grp_cnt > 0).then(|| grp_cnt.to_string());
    let mut changed = false;

    section_disclosure(ui, pal, "deck_edit_groups", "Concurrent Groups (llama-swap groups:)", badge.as_deref(), false, |ui| {
        let groups = &mut state.cfg.routing_sets[set_idx].concurrent_groups;
        if strip_button(ui, pal, "+ Add Group", false).clicked() {
            groups.push(SwapGroup { name: format!("group-{}", groups.len() + 1), ..SwapGroup::default() });
            changed = true;
        }
        let mut del_idx: Option<usize> = None;
        for (idx, grp) in groups.iter_mut().enumerate() {
            ui.add_space(3.0);
            recessed_card_frame(pal).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Name:").size(10.5).color(pal.text_muted));
                    ui.add(egui::TextEdit::singleline(&mut grp.name).desired_width(120.0));
                    capsule_toggle_labeled(ui, pal, &mut grp.swap, "Swap");
                    capsule_toggle_labeled(ui, pal, &mut grp.exclusive, "Exclusive");
                    capsule_toggle_labeled(ui, pal, &mut grp.persistent, "Persistent");
                    if mini_icon_button(ui, pal, MiniIcon::Trash, "Delete group", true).clicked() { del_idx = Some(idx); }
                });
                let mut mem_csv = grp.members.join(", ");
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Members:").size(10.5).color(pal.text_muted));
                    if ui.add(egui::TextEdit::singleline(&mut mem_csv).hint_text("model aliases or profile IDs").desired_width(240.0)).changed() {
                        grp.members = mem_csv.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
                    }
                    if !linked_choices.is_empty() {
                        egui::ComboBox::from_id_salt(("grp_add_mem", idx)).width(110.0).selected_text("+ Add...").show_ui(ui, |ui| {
                            for (_, alias) in &linked_choices {
                                if ui.selectable_label(false, alias).clicked() && !grp.members.contains(alias) {
                                    grp.members.push(alias.clone());
                                    changed = true;
                                }
                            }
                        });
                    }
                });
            });
        }
        if let Some(i) = del_idx { groups.remove(i); changed = true; }
    });
    if changed { actions.push(AppAction::SaveConfig); }
}