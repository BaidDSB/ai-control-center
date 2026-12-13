//! MODULE: src/ui/views/sidebar.rs
//! OWNS: Left Model Groups accordion & Profile sidebar with search, quick-launch & Edit-mode controls.
//! DEPENDS_ON: app, config, eframe::egui, ui::kit, ui::views::sidebar_ops
//! INVARIANTS: Selection/launch emit `AppAction`; Edit-mode mutations delegate to `sidebar_ops`.
//! TESTS: tests/arch_guards.rs

use super::sidebar_ops::{SidebarMutation, apply_sidebar_mutation};
use crate::app::{AppAction, AppState};
use crate::config::{ModelProfile, profile_matches_search};
use crate::ui::kit::{
    MiniIcon, Palette, accordion_header, mini_icon_button, pill_badge, rgb_to_color32,
    search_input_box,
};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Ui, Vec2};

/// Renders the searchable Model Groups & Profiles sidebar.
pub fn draw_sidebar(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Model Library")
                .size(13.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if mini_icon_button(ui, pal, MiniIcon::Refresh, "Rescan model directories", false)
                .clicked()
            {
                actions.push(AppAction::RescanModels);
            }
            if state.edit_mode
                && mini_icon_button(ui, pal, MiniIcon::Plus, "Add new Model Group", false).clicked()
            {
                apply_sidebar_mutation(state, SidebarMutation::AddGroup, actions);
            }
        });
    });

    ui.add_space(4.0);
    search_input_box(ui, pal, &mut state.profile_search, "Filter models, engines...");
    ui.add_space(6.0);

    let mut pending_mut: Option<SidebarMutation> = None;
    let search_q = state.profile_search.clone();
    let edit_mode = state.edit_mode;
    let sel_g = state.cfg.selected_group_idx;
    let sel_p = state.cfg.selected_profile_idx;
    let group_count = state.cfg.groups.len();

    egui::ScrollArea::vertical()
        .id_salt("sidebar_model_groups")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for g_idx in 0..group_count {
                let grp = &state.cfg.groups[g_idx];
                let matching_indices: Vec<usize> = grp
                    .profiles
                    .iter()
                    .enumerate()
                    .filter(|(_, prof)| {
                        let eng_name = state
                            .cfg
                            .find_engine_family(&prof.engine_family_id)
                            .map(|f| f.name.as_str())
                            .unwrap_or("");
                        profile_matches_search(&grp.title, &grp.subtitle, prof, eng_name, &search_q)
                    })
                    .map(|(idx, _)| idx)
                    .collect();

                if !search_q.trim().is_empty() && matching_indices.is_empty() {
                    continue;
                }

                let exp_id = ui.make_persistent_id(("grp_open", g_idx));
                let default_open = g_idx == sel_g || !search_q.trim().is_empty();
                let mut expanded =
                    ui.data_mut(|d| d.get_temp::<bool>(exp_id).unwrap_or(default_open));
                if !search_q.trim().is_empty() {
                    expanded = true;
                }

                if accordion_header(
                    ui,
                    pal,
                    &grp.title,
                    &grp.subtitle,
                    matching_indices.len(),
                    expanded,
                )
                .clicked()
                {
                    expanded = !expanded;
                    actions.push(AppAction::SelectGroup(g_idx));
                }
                ui.data_mut(|d| d.insert_temp(exp_id, expanded));

                if edit_mode {
                    draw_group_edit_bar(ui, pal, g_idx, group_count, &mut pending_mut);
                }

                if expanded {
                    ui.add_space(2.0);
                    let prof_count = grp.profiles.len();
                    for p_idx in matching_indices {
                        let prof = &grp.profiles[p_idx];
                        let selected = g_idx == sel_g && p_idx == sel_p;
                        let eng_rgb = state
                            .cfg
                            .find_engine_family(&prof.engine_family_id)
                            .map(|f| rgb_to_color32(f.color_rgb))
                            .unwrap_or(pal.accent);
                        let uses_rpc = state.cfg.profile_needs_rpc(prof);

                        draw_profile_row(
                            ui,
                            pal,
                            prof,
                            eng_rgb,
                            uses_rpc,
                            selected,
                            edit_mode,
                            g_idx,
                            p_idx,
                            prof_count,
                            actions,
                            &mut pending_mut,
                        );
                    }
                    ui.add_space(4.0);
                }
            }
        });

    if let Some(m) = pending_mut {
        apply_sidebar_mutation(state, m, actions);
    }
}

fn draw_group_edit_bar(
    ui: &mut Ui,
    pal: &Palette,
    g_idx: usize,
    group_count: usize,
    pending_mut: &mut Option<SidebarMutation>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        if mini_icon_button(ui, pal, MiniIcon::Plus, "Add profile to group", false).clicked() {
            *pending_mut = Some(SidebarMutation::AddProfile(g_idx));
        }
        if mini_icon_button(
            ui,
            pal,
            MiniIcon::Folder,
            "Import portable .toml profile into group",
            false,
        )
        .clicked()
        {
            *pending_mut = Some(SidebarMutation::ImportProfile(g_idx));
        }
        if g_idx > 0
            && mini_icon_button(ui, pal, MiniIcon::Up, "Move group up", false).clicked()
        {
            *pending_mut = Some(SidebarMutation::MoveGroupUp(g_idx));
        }
        if g_idx + 1 < group_count
            && mini_icon_button(ui, pal, MiniIcon::Down, "Move group down", false).clicked()
        {
            *pending_mut = Some(SidebarMutation::MoveGroupDown(g_idx));
        }
        if group_count > 1
            && mini_icon_button(ui, pal, MiniIcon::Trash, "Delete group", true).clicked()
        {
            *pending_mut = Some(SidebarMutation::DeleteGroup(g_idx));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_profile_row(
    ui: &mut Ui,
    pal: &Palette,
    prof: &ModelProfile,
    eng_col: Color32,
    uses_rpc: bool,
    selected: bool,
    edit_mode: bool,
    g_idx: usize,
    p_idx: usize,
    prof_count: usize,
    actions: &mut Vec<AppAction>,
    pending_mut: &mut Option<SidebarMutation>,
) {
    let fill = if selected { pal.accent_soft } else { Color32::TRANSPARENT };
    let stroke = if selected {
        Stroke::new(1.0, pal.accent)
    } else {
        Stroke::new(1.0, Color32::TRANSPARENT)
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 3.2, eng_col);

                let name = if prof.name.trim().is_empty() {
                    &prof.id
                } else {
                    &prof.name
                };
                let lbl = ui.add(
                    egui::Label::new(
                        RichText::new(name)
                            .size(12.0)
                            .color(if selected { pal.text_primary } else { pal.text_secondary }),
                    )
                    .sense(egui::Sense::click())
                    .truncate(),
                );
                if lbl.clicked() {
                    actions.push(AppAction::SelectProfile {
                        group_idx: g_idx,
                        profile_idx: p_idx,
                    });
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if edit_mode {
                        if prof_count > 1
                            && mini_icon_button(ui, pal, MiniIcon::Trash, "Delete profile", true)
                                .clicked()
                        {
                            *pending_mut = Some(SidebarMutation::DeleteProfile(g_idx, p_idx));
                        }
                        if mini_icon_button(ui, pal, MiniIcon::Copy, "Duplicate profile", false)
                            .clicked()
                        {
                            *pending_mut = Some(SidebarMutation::DuplicateProfile(g_idx, p_idx));
                        }
                        if mini_icon_button(
                            ui,
                            pal,
                            MiniIcon::Folder,
                            "Export portable .toml profile",
                            false,
                        )
                        .clicked()
                        {
                            *pending_mut = Some(SidebarMutation::ExportProfile(g_idx, p_idx));
                        }
                        if p_idx + 1 < prof_count
                            && mini_icon_button(ui, pal, MiniIcon::Down, "Move down", false)
                                .clicked()
                        {
                            *pending_mut = Some(SidebarMutation::MoveProfileDown(g_idx, p_idx));
                        }
                        if p_idx > 0
                            && mini_icon_button(ui, pal, MiniIcon::Up, "Move up", false).clicked()
                        {
                            *pending_mut = Some(SidebarMutation::MoveProfileUp(g_idx, p_idx));
                        }
                    } else if selected
                        && mini_icon_button(ui, pal, MiniIcon::Play, "Launch profile directly", false)
                            .clicked()
                    {
                        actions.push(AppAction::LaunchSelectedProfile);
                    }

                    if uses_rpc {
                        pill_badge(ui, pal, "RPC", pal.info);
                    }
                });
            });
        });
}