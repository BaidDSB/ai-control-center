//! MODULE: src/ui/views/deck.rs
//! OWNS: Exact v1.9.0 unified Launch Bar + Routing Sets deck (pills, themed OpenCode sync, 2-row chips).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit
//! INVARIANTS: Router mode / No Autoload / Set editor appear strictly in Edit Mode; chips show alias + engine.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{ProfileRpcPolicy, RoutingMode, RoutingSet, make_unique_id};
use crate::ui::kit::{
    ChipSpec, MiniIcon, Palette, hero_button, linked_model_chip,
    mini_icon_button, pill_badge, rgb_to_color32, routing_set_pill, semibold_family,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2};

pub fn draw_routing_deck(ui: &mut Ui, state: &mut AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    draw_launch_action_bar(ui, state, pal, actions);
    ui.add_space(3.0);
    ui.separator();
    ui.add_space(2.0);
    egui::ScrollArea::vertical().id_salt("cc_v19_routing_scroll").auto_shrink([false, false]).show(ui, |ui| {
        draw_routing_header_row(ui, state, pal, actions);
        ui.add_space(4.0);
        draw_set_pills_row(ui, state, pal, actions);
        let set_idx = state.cfg.selected_set_idx;
        if set_idx >= state.cfg.routing_sets.len() { return; }
        if state.edit_mode { super::deck_edit::draw_edit_set_details(ui, state, set_idx, pal, actions); }
        ui.add_space(5.0);
        draw_linked_chips_row(ui, state, set_idx, pal, actions);
    });
}

fn draw_launch_action_bar(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let active_set_name = state.selected_set().map(|s| s.name.as_str()).unwrap_or("Set");
    let loaded_col = if pal.is_light { Color32::from_rgb(14, 124, 78) } else { Color32::from_rgb(52, 211, 153) };
    ui.horizontal_wrapped(|ui| {
        if hero_button(ui, &format!("LAUNCH SET: {active_set_name}"), pal.accent, 150.0).clicked() {
            actions.push(AppAction::LaunchActiveSet);
        }
        let direct_btn = egui::Button::new(RichText::new("Load Selected").size(11.0).family(semibold_family()).color(pal.btn_idle_text))
            .fill(pal.btn_idle).corner_radius(CornerRadius::same(7));
        if ui.add_sized([102.0, 25.0], direct_btn).on_hover_text("Launch the currently selected sub-profile directly without llama-swap.").clicked() {
            actions.push(AppAction::LaunchSelectedProfile);
        }
        let can_soft = state.procs.backend && state.swap_running.as_ref().is_some_and(|v| !v.is_empty());
        if ui.add_enabled(can_soft, egui::Button::new("Soft Unload").corner_radius(CornerRadius::same(7)).min_size(Vec2::new(78.0, 25.0)))
            .on_hover_text("Unload active llama-swap model from VRAM without stopping the router.").clicked()
        {
            actions.push(AppAction::SoftUnloadSwap);
        }
        let unload_col = Color32::from_rgb(220, 38, 38);
        let unload_btn = if pal.is_oled {
            egui::Button::new(RichText::new("UNLOAD").size(11.0).family(semibold_family()).color(unload_col))
                .fill(Color32::BLACK).stroke(Stroke::new(1.3, unload_col)).corner_radius(CornerRadius::same(7))
        } else {
            egui::Button::new(RichText::new("UNLOAD").size(11.0).family(semibold_family()).color(Color32::WHITE))
                .fill(Color32::from_rgb(153, 27, 27)).corner_radius(CornerRadius::same(7))
        };
        if ui.add_sized([74.0, 25.0], unload_btn).clicked() { actions.push(AppAction::UnloadBackend); }

        if state.procs.backend {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);
            if let Some(ref models) = state.swap_running {
                if models.is_empty() {
                    pill_badge(ui, pal, "Swap: Idle", pal.text_muted);
                } else {
                    let joined = models.iter().map(|m| m.model.as_str()).collect::<Vec<_>>().join(", ");
                    let live_lbl = format!("Live: {joined}");
                    let live_btn = egui::Button::new(RichText::new(&live_lbl).size(11.0).family(semibold_family()).color(loaded_col))
                        .fill(if pal.is_oled { Color32::BLACK } else { loaded_col.gamma_multiply(0.14) })
                        .stroke(Stroke::new(if pal.is_oled { 1.1 } else { 1.0 }, if pal.is_oled { loaded_col } else { loaded_col.gamma_multiply(0.55) }))
                        .corner_radius(CornerRadius::same(7)).min_size(Vec2::new(0.0, 24.0));
                    if ui.add(live_btn).on_hover_text("Click to Soft Unload VRAM without stopping the router.").clicked() {
                        actions.push(AppAction::SoftUnloadSwap);
                    }
                }
            } else if let Some(b) = state.running.backend.as_ref() {
                pill_badge(ui, pal, &format!("Live: {}", b.label), loaded_col);
            }
        }
    });
}

fn draw_routing_header_row(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(RichText::new("ROUTING SETS (OWU MULTI-ENGINE SWITCHING)").size(11.5).family(semibold_family()).color(if state.edit_mode { pal.edit_hl } else { pal.text_muted })).selectable(false));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(s) = state.selected_set() {
                if ui.small_button("Unsync").on_hover_text("Remove this Routing Set provider from opencode.json.").clicked() {
                    actions.push(AppAction::UnsyncOpenCode);
                }
                let sync_btn = if pal.is_oled {
                    egui::Button::new(RichText::new("Sync OpenCode").size(10.5).family(semibold_family()).color(pal.accent))
                        .fill(Color32::BLACK).stroke(Stroke::new(1.0, pal.accent)).corner_radius(CornerRadius::same(5))
                } else {
                    egui::Button::new(RichText::new("Sync OpenCode").size(10.5).family(semibold_family()).color(pal.btn_idle_text))
                        .fill(pal.btn_idle).corner_radius(CornerRadius::same(5))
                };
                if ui.add(sync_btn).on_hover_text("Write this Routing Set into opencode.json in exact UI order.").clicked() {
                    actions.push(AppAction::SyncOpenCode);
                }
                ui.separator();
                let mtag = if s.mode == RoutingMode::LlamaIni { "models.ini" } else { "llama-swap" };
                let (peers, grps) = (s.peers.iter().filter(|p| p.enabled).count(), s.concurrent_groups.len());
                let mut meta = format!("Router: {mtag}");
                if s.mode != RoutingMode::LlamaIni {
                    if peers > 0 { meta.push_str(&format!(" | {peers} peer(s)")); }
                    if grps > 0 { meta.push_str(&format!(" | {grps} group(s)")); }
                }
                ui.label(RichText::new(meta).size(10.5).color(pal.accent));
            }
        });
    });
}

fn draw_set_pills_row(ui: &mut Ui, state: &mut AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let (set_count, cur) = (state.cfg.routing_sets.len(), state.cfg.selected_set_idx);
    let (mut swap_req, mut del_active) = (None, false);
    let draft_id = ui.make_persistent_id("cc_v19_new_set_draft");
    let mut new_name = ui.data_mut(|d| d.get_temp::<String>(draft_id).unwrap_or_default());

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
        let snap: Vec<_> = state.cfg.routing_sets.iter().enumerate().map(|(i, s)| (i, s.name.clone(), s.profile_ids.len(), s.description.clone())).collect();
        for (sidx, name, cnt, desc) in snap {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if routing_set_pill(ui, pal, &name, cnt, sidx == cur, &desc).clicked() {
                    actions.push(AppAction::SelectRoutingSet(sidx));
                }
                if state.edit_mode && set_count > 1 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if sidx > 0 && mini_icon_button(ui, pal, MiniIcon::Left, "Move Routing Set left", false).clicked() { swap_req = Some((sidx, sidx - 1)); }
                        if sidx + 1 < set_count && mini_icon_button(ui, pal, MiniIcon::Right, "Move Routing Set right", false).clicked() { swap_req = Some((sidx, sidx + 1)); }
                    });
                }
            });
        }
        if state.edit_mode {
            ui.add(egui::TextEdit::singleline(&mut new_name).hint_text("New Set...").desired_width(120.0));
            if ui.button("+ Set").clicked() && !new_name.trim().is_empty() {
                let ids: Vec<String> = state.cfg.routing_sets.iter().map(|s| s.id.clone()).collect();
                let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
                let name = new_name.trim().to_string();
                state.cfg.routing_sets.push(RoutingSet { id: make_unique_id(&name, refs), name, description: "Cross-family multi-engine routing set.".to_string(), profile_ids: Vec::new(), ..RoutingSet::default() });
                state.cfg.selected_set_idx = state.cfg.routing_sets.len() - 1;
                new_name.clear();
                actions.push(AppAction::SaveConfig);
            }
            if set_count > 1 && ui.add(egui::Button::new(RichText::new("Del").color(Color32::WHITE)).fill(Color32::from_rgb(145, 32, 38))).clicked() {
                del_active = true;
            }
        }
    });

    ui.data_mut(|d| d.insert_temp(draft_id, new_name));
    if let Some((a, b)) = swap_req {
        state.cfg.routing_sets.swap(a, b);
        if state.cfg.selected_set_idx == a { state.cfg.selected_set_idx = b; } else if state.cfg.selected_set_idx == b { state.cfg.selected_set_idx = a; }
        actions.push(AppAction::SaveConfig);
    }
    if del_active && state.cfg.routing_sets.len() > 1 {
        state.cfg.routing_sets.remove(cur);
        state.cfg.clamp_selections();
        actions.push(AppAction::SaveConfig);
    }
}

fn draw_linked_chips_row(ui: &mut Ui, state: &mut AppState, set_idx: usize, pal: &Palette, actions: &mut Vec<AppAction>) {
    let set = &state.cfg.routing_sets[set_idx];
    let (set_id, set_desc, pids) = (set.id.clone(), set.description.clone(), set.profile_ids.clone());
    let default_pid = pids.first().cloned().unwrap_or_default();
    let session_ov = state.session_initial_pid.get(&set_id).cloned();
    let eff_init = set.effective_initial_pid(session_ov.as_deref()).unwrap_or("").to_string();
    let warnings = state.cfg.detect_rpc_peer_collisions(set);

    if !eff_init.is_empty() && eff_init != default_pid {
        let init_alias = state.cfg.find_profile(&eff_init).map(|p| p.swap_model_id()).unwrap_or_else(|| eff_init.clone());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Session 1st Load: {init_alias} (reverts to Default on restart)")).size(10.5).family(semibold_family()).color(pal.accent));
            if ui.small_button("Reset 1st").clicked() { actions.push(AppAction::ResetSessionFirst(set_id.clone())); }
        });
        ui.add_space(3.0);
    }
    for w in &warnings {
        ui.label(RichText::new(format!("Warning: {w}")).size(10.5).family(semibold_family()).color(pal.warning));
    }
    if !state.edit_mode && !set_desc.trim().is_empty() {
        ui.add(egui::Label::new(RichText::new(&set_desc).size(11.0).color(pal.text_muted)).selectable(false));
        ui.add_space(4.0);
    }
    if pids.is_empty() {
        ui.label(RichText::new("No profiles linked yet. Enable Edit Mode and click '+ Link' on any Sub-Profile below.").size(11.0).color(pal.text_muted));
        return;
    }

    let sel_pid = state.selected_profile().map(|p| p.id.clone()).unwrap_or_default();
    let active_backend_rpc = state.procs.backend
        && state.running.backend.as_ref().is_some_and(|b| !b.rpc_endpoint.trim().is_empty());
    let rpc_up = state.cfg.secondary.rpc_endpoint().is_some()
        && (active_backend_rpc || state.rpc_online.unwrap_or(true));
    let loaded_keys: Vec<String> = state.swap_running.as_ref().map(|v| v.iter().map(|m| m.model.clone()).collect()).unwrap_or_default();
    let (lcount, mut move_req, mut unlink_req) = (pids.len(), None, None);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (li, pid) in pids.iter().enumerate() {
            let Some(meta) = find_chip_meta(state, pid) else { continue; };
            let (gi, pi) = (meta.gi, meta.pi);
            let primary_loaded = loaded_keys.iter().any(|m| m.eq_ignore_ascii_case(&meta.alias));
            let twin_loaded = meta.twin_alias.as_deref().is_some_and(|ta| loaded_keys.iter().any(|m| m.eq_ignore_ascii_case(ta)));
            let is_loaded = primary_loaded || twin_loaded;
            let chip_rpc_up = if twin_loaded && !primary_loaded {
                false
            } else if primary_loaded && active_backend_rpc {
                true
            } else {
                rpc_up
            };
            let rpc_badge = if !meta.use_rpc {
                ""
            } else if meta.has_pair {
                if chip_rpc_up { "RPC" } else { "Local" }
            } else if meta.is_strict {
                "RPC*"
            } else if chip_rpc_up {
                "RPC"
            } else {
                "Local"
            };
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let resp = linked_model_chip(ui, pal, &ChipSpec {
                    label: &meta.alias, engine_label: &meta.eng_name, engine_color: meta.eng_col,
                    is_default: li == 0, is_first: *pid == eff_init, is_selected: sel_pid == *pid,
                    is_loaded, rpc_badge, rpc_online: chip_rpc_up, has_pair: meta.has_pair,
                }).on_hover_text(meta.tip);
                if resp.clicked() {
                    actions.push(AppAction::SelectProfile { group_idx: gi, profile_idx: pi });
                    if li == 0 { actions.push(AppAction::ResetSessionFirst(set_id.clone())); }
                    else { actions.push(AppAction::PromoteSessionFirst { set_id: set_id.clone(), profile_id: pid.clone() }); }
                }
                if state.edit_mode {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if li > 0 && mini_icon_button(ui, pal, MiniIcon::Left, "Move profile left", false).clicked() { move_req = Some((li, li - 1)); }
                        if li + 1 < lcount && mini_icon_button(ui, pal, MiniIcon::Right, "Move profile right", false).clicked() { move_req = Some((li, li + 1)); }
                        if mini_icon_button(ui, pal, MiniIcon::Close, "Unlink profile from set", true).clicked() { unlink_req = Some(li); }
                    });
                }
            });
        }
    });

    if let Some((a, b)) = move_req {
        state.cfg.routing_sets[set_idx].profile_ids.swap(a, b);
        if a == 0 || b == 0 { actions.push(AppAction::ResetSessionFirst(set_id)); }
        actions.push(AppAction::SaveConfig);
    } else if let Some(li) = unlink_req {
        state.cfg.routing_sets[set_idx].profile_ids.remove(li);
        actions.push(AppAction::SaveConfig);
    }
}

struct ChipMeta {
    gi: usize,
    pi: usize,
    alias: String,
    twin_alias: Option<String>,
    eng_name: String,
    eng_col: Color32,
    use_rpc: bool,
    is_strict: bool,
    has_pair: bool,
    tip: String,
}

fn find_chip_meta(state: &AppState, pid: &str) -> Option<ChipMeta> {
    for (gi, g) in state.cfg.groups.iter().enumerate() {
        for (pi, p) in g.profiles.iter().enumerate() {
            if p.id == pid {
                let fam = state.cfg.find_engine_family(&p.engine_family_id);
                let eng_name = fam.map(|f| f.name.clone()).unwrap_or_else(|| "Engine".to_string());
                let eng_col = fam.map(|f| rgb_to_color32(f.color_rgb)).unwrap_or(Color32::from_rgb(59, 130, 246));
                let use_rpc = state.cfg.profile_needs_rpc(p);
                let pol = state.cfg.effective_rpc_policy(p);
                let twin = if use_rpc
                    && pol == ProfileRpcPolicy::PairedFallback
                    && !p.paired_local_profile_id.trim().is_empty()
                {
                    state.cfg.find_profile(&p.paired_local_profile_id)
                } else {
                    None
                };
                let has_pair = twin.is_some();
                let twin_alias = twin.map(|t| t.swap_model_id());
                let alias = p.swap_model_id();
                let tip = format!("{} -> {} [{}]\nClick to inspect & set as 1st startup model for this session.", g.title, p.name, eng_name);
                return Some(ChipMeta {
                    gi,
                    pi,
                    alias,
                    twin_alias,
                    eng_name,
                    eng_col,
                    use_rpc,
                    is_strict: pol == ProfileRpcPolicy::Strict,
                    has_pair,
                    tip,
                });
            }
        }
    }
    None
}