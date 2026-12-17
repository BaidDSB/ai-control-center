//! MODULE: src/ui/views/sidebar.rs
//! OWNS: Exact v1.9.0 MODEL GROUPS single-open accordion & multi-line sub-profile cards.
//! DEPENDS_ON: app, config, eframe::egui, ui::kit, ui::views::sidebar_ops
//! INVARIANTS: Selection/launch emit `AppAction`; Edit-mode mutations delegate to `sidebar_ops`.
//! TESTS: tests/arch_guards.rs

use super::sidebar_ops::{SidebarMutation, apply_sidebar_mutation};
use crate::app::{AppAction, AppState};
use crate::config::{ModelProfile, profile_matches_search};
use crate::ui::kit::{
    Palette, accordion_header, contrast_text_on, pill_badge, recessed_card_frame, rgb_to_color32,
    search_input_box, semibold_family,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

pub fn draw_sidebar(ui: &mut Ui, state: &mut AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let linked_col = if pal.is_light { Color32::from_rgb(14, 124, 78) } else { Color32::from_rgb(52, 211, 153) };
    let pair_col = if pal.is_light { Color32::from_rgb(8, 120, 145) } else { Color32::from_rgb(34, 211, 238) };
    let edit_mode = state.edit_mode;

    ui.add(egui::Label::new(RichText::new("MODEL GROUPS").size(12.5).family(semibold_family()).color(if edit_mode { pal.edit_hl } else { pal.text_primary })).selectable(false));
    ui.add_space(6.0);
    search_input_box(ui, pal, &mut state.profile_search, "Search model groups or sub-profiles...");

    let grp_draft_id = ui.make_persistent_id("cc_v19_new_grp_draft");
    let prof_draft_id = ui.make_persistent_id("cc_v19_new_prof_draft");
    let open_grp_id = ui.make_persistent_id("cc_v19_expanded_grp");
    let mut new_grp_name = ui.data_mut(|d| d.get_temp::<String>(grp_draft_id).unwrap_or_default());
    let mut new_prof_name = ui.data_mut(|d| d.get_temp::<String>(prof_draft_id).unwrap_or_default());
    let mut expanded_grp = ui.data_mut(|d| d.get_temp::<Option<usize>>(open_grp_id).unwrap_or(Some(state.cfg.selected_group_idx)));

    let mut pending_mut: Option<SidebarMutation> = None;
    if edit_mode {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 72.0).max(90.0);
            ui.add(egui::TextEdit::singleline(&mut new_grp_name).hint_text("New Model Group...").desired_width(w));
            if ui.button("+ Group").clicked() && !new_grp_name.trim().is_empty() {
                pending_mut = Some(SidebarMutation::AddGroup(new_grp_name.clone()));
                new_grp_name.clear();
            }
        });
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    let search_q = state.profile_search.trim().to_string();
    let active_links: Vec<String> = state.selected_set().map(|s| s.profile_ids.clone()).unwrap_or_default();
    let (sel_g, sel_p, glen) = (state.cfg.selected_group_idx, state.cfg.selected_profile_idx, state.cfg.groups.len());

    egui::ScrollArea::vertical().id_salt("cc_v19_accordion_scroll").auto_shrink([false, false]).show(ui, |ui| {
        let mut matched = 0usize;
        for g_idx in 0..glen {
            let grp = &state.cfg.groups[g_idx];
            let matching: Vec<usize> = grp.profiles.iter().enumerate().filter(|(_, p)| {
                let eng = state.cfg.find_engine_family(&p.engine_family_id).map(|f| f.name.as_str()).unwrap_or("");
                profile_matches_search(&grp.title, &grp.subtitle, p, eng, &search_q)
            }).map(|(i, _)| i).collect();

            if !search_q.is_empty() && matching.is_empty() { continue; }
            matched += 1;
            let is_open = if !search_q.is_empty() { true } else { expanded_grp == Some(g_idx) };

            if accordion_header(ui, pal, &grp.title, &grp.subtitle, grp.profiles.len(), is_open).clicked() {
                if expanded_grp == Some(g_idx) { expanded_grp = None; } else {
                    expanded_grp = Some(g_idx);
                    if sel_g != g_idx { actions.push(AppAction::SelectGroup(g_idx)); }
                }
            }

            if is_open {
                ui.add_space(3.0);
                let indent_w = (ui.available_width() - 8.0).max(130.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.allocate_ui_with_layout(Vec2::new(indent_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_min_width(indent_w);
                        ui.set_max_width(indent_w);
                        recessed_card_frame(pal).show(ui, |ui| {
                            ui.set_min_width((indent_w - 18.0).max(110.0));
                            if !grp.subtitle.trim().is_empty() || edit_mode {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(RichText::new(&grp.subtitle).size(10.5).color(pal.text_muted)).truncate().selectable(false));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Import").on_hover_text("Import portable profile (.toml)").clicked() {
                                            pending_mut = Some(SidebarMutation::ImportProfile(g_idx));
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                            if edit_mode {
                                draw_group_edit_controls(ui, pal, g_idx, glen, &mut new_prof_name, &mut pending_mut);
                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);
                            }
                            let plen = grp.profiles.len();
                            for p_idx in matching {
                                let p = &grp.profiles[p_idx];
                                let fam = state.cfg.find_engine_family(&p.engine_family_id);
                                let eng_name = fam.map(|f| f.name.as_str()).unwrap_or("Engine");
                                let eng_col = fam.map(|f| rgb_to_color32(f.color_rgb)).unwrap_or(pal.accent);
                                let pair_name = find_pair_label(state, p);
                                draw_profile_card(
                                    ui, pal, p, eng_name, eng_col, state.cfg.profile_needs_rpc(p),
                                    active_links.contains(&p.id), pair_name.as_deref(), g_idx == sel_g && p_idx == sel_p,
                                    edit_mode, g_idx, p_idx, plen, linked_col, pair_col,
                                    (indent_w - 36.0).max(115.0), actions, &mut pending_mut,
                                );
                                ui.add_space(3.0);
                            }
                        });
                    });
                });
            }
            ui.add_space(4.0);
        }
        if !search_q.is_empty() && matched == 0 {
            ui.label(RichText::new("No matching groups or sub-profiles.").size(11.0).color(pal.text_muted));
        }
    });

    ui.data_mut(|d| {
        d.insert_temp(grp_draft_id, new_grp_name);
        d.insert_temp(prof_draft_id, new_prof_name);
        d.insert_temp(open_grp_id, expanded_grp);
    });
    if let Some(m) = pending_mut { apply_sidebar_mutation(state, m, actions); }
}

fn find_pair_label(state: &AppState, prof: &ModelProfile) -> Option<String> {
    if !prof.paired_local_profile_id.trim().is_empty() {
        return state.cfg.find_profile(&prof.paired_local_profile_id).map(|t| t.name.clone());
    }
    state.cfg.groups.iter().flat_map(|g| g.profiles.iter()).find(|o| o.paired_local_profile_id == prof.id).map(|p| p.name.clone())
}

fn draw_group_edit_controls(ui: &mut Ui, pal: &Palette, idx: usize, glen: usize, new_prof: &mut String, pending: &mut Option<SidebarMutation>) {
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(idx > 0, egui::Button::new("^ Group").min_size(Vec2::new(58.0, 20.0))).clicked() { *pending = Some(SidebarMutation::MoveGroupUp(idx)); }
        if ui.add_enabled(idx + 1 < glen, egui::Button::new("v Group").min_size(Vec2::new(58.0, 20.0))).clicked() { *pending = Some(SidebarMutation::MoveGroupDown(idx)); }
        if glen > 1 {
            let dc = Color32::from_rgb(220, 38, 38);
            let del_b = if pal.is_oled { egui::Button::new(RichText::new("Del Group").size(11.0).color(dc)).fill(Color32::BLACK).stroke(Stroke::new(1.0, dc)) }
                else { egui::Button::new(RichText::new("Del Group").size(11.0).color(Color32::WHITE)).fill(Color32::from_rgb(145, 32, 38)) };
            if ui.add(del_b).clicked() { *pending = Some(SidebarMutation::DeleteGroup(idx)); }
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 62.0).max(80.0);
        ui.add(egui::TextEdit::singleline(new_prof).hint_text("New sub-profile...").desired_width(w));
        if ui.button("+ Add").clicked() && !new_prof.trim().is_empty() {
            *pending = Some(SidebarMutation::AddProfile(idx, new_prof.clone()));
            new_prof.clear();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_profile_card(
    ui: &mut Ui, pal: &Palette, p: &ModelProfile, eng_name: &str, eng_col: Color32,
    uses_rpc: bool, is_linked: bool, pair_name: Option<&str>, is_sel: bool, edit_mode: bool,
    g_idx: usize, p_idx: usize, plen: usize, linked_col: Color32, pair_col: Color32,
    min_w: f32, actions: &mut Vec<AppAction>, pending_mut: &mut Option<SidebarMutation>,
) {
    let bar_col = if is_sel { linked_col } else { pal.accent };
    let card_fill = if pal.is_oled { Color32::BLACK } else if is_sel { pal.item_sel_bg } else { pal.item_bg };
    let resp = Frame::NONE
        .fill(card_fill)
        .stroke(Stroke::new(if is_sel { 1.3 } else { 1.0 }, if is_sel { bar_col } else { pal.item_border }))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin { left: 10, right: 6, top: 4, bottom: 4 })
        .show(ui, |ui| {
            ui.set_min_width(min_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            let pname = if p.name.trim().is_empty() { &p.id } else { &p.name };
            ui.add(egui::Label::new(RichText::new(pname).size(11.5).family(semibold_family()).color(pal.text_primary)).wrap().selectable(false));
            ui.horizontal_wrapped(|ui| {
                pill_badge(ui, pal, eng_name, eng_col);
                if uses_rpc { pill_badge(ui, pal, "RPC", linked_col); }
                if is_linked { pill_badge(ui, pal, "In Set", linked_col); }
                if let Some(pn) = pair_name { pill_badge(ui, pal, &format!("Paired: {pn}"), pair_col); }
            });
            if !p.role_tag.trim().is_empty() {
                ui.add(egui::Label::new(RichText::new(&p.role_tag).size(10.5).color(pal.text_muted)).wrap().selectable(false));
            }
        });

    if is_sel {
        let r = resp.response.rect;
        ui.painter().rect_filled(Rect::from_min_max(Pos2::new(r.left() + 3.0, r.top() + 5.0), Pos2::new(r.left() + 6.0, r.bottom() - 5.0)), CornerRadius::same(2), bar_col);
    }
    if ui.interact(resp.response.rect, ui.make_persistent_id(("cc_v19_sub", g_idx, p_idx)), Sense::click()).clicked() {
        actions.push(AppAction::SelectProfile { group_idx: g_idx, profile_idx: p_idx });
    }
    if edit_mode {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(6.0);
            let link_lbl = if is_linked { "Unlink" } else { "+ Link" };
            let link_btn = if pal.is_oled {
                egui::Button::new(RichText::new(link_lbl).size(10.5).color(if is_linked { linked_col } else { pal.text_primary }))
                    .fill(Color32::BLACK).stroke(Stroke::new(1.0, if is_linked { linked_col } else { pal.item_border }))
            } else {
                let fill = if is_linked { Color32::from_rgb(16, 125, 78) } else { pal.btn_idle };
                egui::Button::new(RichText::new(link_lbl).size(10.5).color(contrast_text_on(fill))).fill(fill)
            };
            if ui.add(link_btn).clicked() { *pending_mut = Some(SidebarMutation::ToggleLinkInSet(p.id.clone())); }
            if ui.add_enabled(p_idx > 0, egui::Button::new("^").min_size(Vec2::new(22.0, 18.0))).clicked() { *pending_mut = Some(SidebarMutation::MoveProfileUp(g_idx, p_idx)); }
            if ui.add_enabled(p_idx + 1 < plen, egui::Button::new("v").min_size(Vec2::new(22.0, 18.0))).clicked() { *pending_mut = Some(SidebarMutation::MoveProfileDown(g_idx, p_idx)); }
            if ui.small_button("Dup").clicked() { *pending_mut = Some(SidebarMutation::DuplicateProfile(g_idx, p_idx)); }
            if ui.small_button("Exp").on_hover_text("Export portable .toml").clicked() { *pending_mut = Some(SidebarMutation::ExportProfile(g_idx, p_idx)); }
            if plen > 1 {
                let dc = Color32::from_rgb(220, 38, 38);
                let del_b = if pal.is_oled { egui::Button::new(RichText::new("Del").size(10.5).color(dc)).fill(Color32::BLACK).stroke(Stroke::new(1.0, dc)) }
                    else { egui::Button::new(RichText::new("Del").size(10.5).color(Color32::WHITE)).fill(Color32::from_rgb(145, 32, 38)) };
                if ui.add(del_b).clicked() { *pending_mut = Some(SidebarMutation::DeleteProfile(g_idx, p_idx)); }
            }
        });
    }
}