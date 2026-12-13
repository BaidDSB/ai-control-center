use super::fonts::semibold_family;
use super::theme::{
    contrast_on, engine_badge_color_for, file_dialog_in, pasteable_singleline, UiPalette,
    ENGINE_COLOR_PALETTE,
};
use super::widgets::{accordion_group_header, elevated_card, ghost_badge, recessed_subcard};
use crate::config::{
    guess_help_key, profile_matches_search, slugify, ModelGroup, ModelProfile, RoutingSet,
    StackConfig, SwapGroup, SwapPeer, ThemeMode,
};
use crate::platform;
use eframe::egui;
use std::collections::HashMap;

pub(crate) struct SidebarDrafts {
    pub search_query: String,
    pub expanded_group_idx: Option<usize>,
    pub new_set_name: String,
    pub new_group_name: String,
    pub new_profile_name: String,
    pub new_engine_label: String,
    pub new_engine_kind: String,
    pub new_engine_dir: String,
    pub new_engine_exe: String,
    pub new_engine_args: String,
    pub new_engine_color: [u8; 3],
    pub rpc_test_status: Option<(bool, String)>,
}

impl SidebarDrafts {
    pub(crate) fn new() -> Self {
        Self {
            search_query: String::new(),
            expanded_group_idx: None,
            new_set_name: String::new(),
            new_group_name: String::new(),
            new_profile_name: String::new(),
            new_engine_label: String::new(),
            new_engine_kind: "llama_cpp".to_string(),
            new_engine_dir: String::new(),
            new_engine_exe: platform::default_exe_name("llama-server"),
            new_engine_args: String::new(),
            new_engine_color: ENGINE_COLOR_PALETTE[1],
            rpc_test_status: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct SidebarOutcome {
    pub save_note: Option<String>,
    pub sync_exes: bool,
    pub reload_help: bool,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_routing_sets_card(
    ui: &mut egui::Ui,
    left_workspace_w: f32,
    edit_mode: bool,
    pal: UiPalette,
    cfg: &mut StackConfig,
    saved_cfg: &mut StackConfig,
    drafts: &mut SidebarDrafts,
    session_initial_pid: &mut HashMap<String, String>,
    rpc_online: Option<bool>,
    status_msg: &mut String,
) -> SidebarOutcome {
    let mut outcome = SidebarOutcome::default();
    let is_light = cfg.theme_mode == ThemeMode::Light;
    let linked_col = if is_light {
        egui::Color32::from_rgb(14, 124, 78)
    } else {
        egui::Color32::from_rgb(52, 211, 153)
    };
    let _ = (&is_light, &linked_col);

    ui.allocate_ui_with_layout(
        egui::vec2(left_workspace_w, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_min_width(left_workspace_w);
            ui.set_max_width(left_workspace_w);
            // EMBEDDED ROUTING SETS CONTENT (inside unified Launch & Routing card)
            egui::Frame::NONE.show(ui, |ui| {
                let inner_w = (left_workspace_w - 4.0).max(200.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                let hdr_col = if edit_mode { pal.edit_hl } else { pal.muted };

                let mut sync_opencode_req = false;
                let mut remove_opencode_req = false;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("ROUTING SETS (OWU MULTI-ENGINE SWITCHING)")
                                .size(11.5)
                                .strong()
                                .color(hdr_col),
                        )
                        .selectable(false),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(s) = cfg.routing_sets.get(cfg.selected_set_idx) {
                            if ui
                                .small_button("Unsync")
                                .on_hover_text(format!(
                                    "Remove provider '{}' from OpenCode config (opencode.json).",
                                    crate::config::opencode_provider_key(s)
                                ))
                                .clicked()
                            {
                                remove_opencode_req = true;
                            }
                            let sync_btn = if pal.is_oled {
                                egui::Button::new(
                                    egui::RichText::new("Sync OpenCode")
                                        .size(10.5)
                                        .family(semibold_family())
                                        .color(pal.accent),
                                )
                                .fill(egui::Color32::BLACK)
                                .stroke(egui::Stroke::new(1.0, pal.accent))
                                .corner_radius(egui::CornerRadius::same(5))
                            } else {
                                egui::Button::new(
                                    egui::RichText::new("Sync OpenCode")
                                        .size(10.5)
                                        .family(semibold_family())
                                        .color(pal.btn_idle_text),
                                )
                                .fill(pal.btn_idle)
                                .corner_radius(egui::CornerRadius::same(5))
                            };
                            if ui
                                .add(sync_btn)
                                .on_hover_text(format!(
                                    "Write '{}' ({} model(s), exact UI order) directly into $OPENCODE_CONFIG without launching.",
                                    s.name,
                                    s.profile_ids.len()
                                ))
                                .clicked()
                            {
                                sync_opencode_req = true;
                            }

                            ui.separator();
                            let mtag = if s.mode == "llama_ini" {
                                "models.ini"
                            } else {
                                "llama-swap"
                            };
                            let peer_cnt = s.peers.iter().filter(|p| p.enabled).count();
                            let grp_cnt = s.concurrent_groups.len();
                            let mut meta_txt = format!("Router: {mtag}");
                            if s.mode != "llama_ini" {
                                if peer_cnt > 0 {
                                    meta_txt.push_str(&format!(" | {peer_cnt} peer(s)"));
                                }
                                if grp_cnt > 0 {
                                    meta_txt.push_str(&format!(" | {grp_cnt} group(s)"));
                                }
                            }
                            ui.label(
                                egui::RichText::new(meta_txt)
                                    .size(10.5)
                                    .color(pal.accent),
                            );
                        }
                    });
                });

                if sync_opencode_req
                    && let Some(active_set) = cfg.routing_sets.get(cfg.selected_set_idx).cloned()
                {
                    match crate::config::sync_routing_set_to_opencode(cfg, &active_set) {
                        Ok(res) => {
                            let fname = res
                                .config_path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("opencode.json");
                            *status_msg = format!(
                                "Synced '{}' ({} models -> provider '{}') to {fname}.",
                                active_set.name, res.model_count, res.provider_key
                            );
                        }
                        Err(e) => {
                            *status_msg = format!("OpenCode sync failed: {e}");
                        }
                    }
                }
                if remove_opencode_req
                    && let Some(active_set) = cfg.routing_sets.get(cfg.selected_set_idx).cloned()
                {
                    match crate::config::remove_routing_set_from_opencode(cfg, &active_set) {
                        Ok(res) => {
                            if res.was_removed {
                                *status_msg = format!(
                                    "Removed provider '{}' from OpenCode config.",
                                    res.provider_key
                                );
                            } else {
                                *status_msg = format!(
                                    "Provider '{}' was not present in OpenCode config.",
                                    res.provider_key
                                );
                            }
                        }
                        Err(e) => {
                            *status_msg = format!("OpenCode unsync failed: {e}");
                        }
                    }
                }

                ui.add_space(4.0);

                // Set Selector Pills + Edit Mode Reorder / Add / Del
                let mut select_set_idx: Option<usize> = None;
                let mut swap_set_req: Option<(usize, usize)> = None;
                let mut del_active_set = false;
                let set_count = cfg.routing_sets.len();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                    for (sidx, set) in cfg.routing_sets.iter().enumerate() {
                        let is_active = sidx == cfg.selected_set_idx;
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if super::widgets::routing_set_pill(
                                ui,
                                pal,
                                &set.name,
                                set.profile_ids.len(),
                                is_active,
                                &set.description,
                            )
                            .clicked()
                            {
                                select_set_idx = Some(sidx);
                            }
                            if edit_mode && set_count > 1 {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if sidx > 0
                                        && super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Left,
                                            false,
                                            "Move Routing Set left",
                                        )
                                        .clicked()
                                    {
                                        swap_set_req = Some((sidx, sidx - 1));
                                    }
                                    if sidx + 1 < set_count
                                        && super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Right,
                                            false,
                                            "Move Routing Set right",
                                        )
                                        .clicked()
                                    {
                                        swap_set_req = Some((sidx, sidx + 1));
                                    }
                                });
                            }
                        });
                    }

                    if edit_mode {
                        pasteable_singleline(ui, &mut drafts.new_set_name, 130.0, "New Set...");
                        if ui.button("+ Set").clicked() && !drafts.new_set_name.trim().is_empty() {
                            let name = drafts.new_set_name.trim().to_string();
                            let id = format!("{}-{}", slugify(&name), cfg.routing_sets.len() + 1);
                            cfg.routing_sets.push(RoutingSet {
                                id,
                                name: name.clone(),
                                description: "Cross-family multi-engine routing set.".to_string(),
                                mode: "llama_swap".to_string(),
                                no_models_autoload: false,
                                profile_ids: Vec::new(),
                                peers: Vec::new(),
                                concurrent_groups: Vec::new(),
                            });
                            cfg.selected_set_idx = cfg.routing_sets.len() - 1;
                            drafts.new_set_name.clear();
                            outcome.save_note = Some(format!("Created Routing Set '{name}'."));
                        }
                        if cfg.routing_sets.len() > 1 {
                            let del_btn = egui::Button::new(
                                egui::RichText::new("Del").color(egui::Color32::WHITE),
                            )
                            .fill(egui::Color32::from_rgb(145, 32, 38));
                            if ui
                                .add(del_btn)
                                .on_hover_text("Delete active Routing Set")
                                .clicked()
                            {
                                del_active_set = true;
                            }
                        }
                    }
                });

                if let Some(sidx) = select_set_idx {
                    cfg.selected_set_idx = sidx;
                    let _ = cfg.save();
                    *saved_cfg = cfg.clone();
                }
                if let Some((a, b)) = swap_set_req
                    && a < cfg.routing_sets.len()
                    && b < cfg.routing_sets.len()
                {
                    cfg.routing_sets.swap(a, b);
                    if cfg.selected_set_idx == a {
                        cfg.selected_set_idx = b;
                    } else if cfg.selected_set_idx == b {
                        cfg.selected_set_idx = a;
                    }
                    outcome.save_note = Some("Reordered Routing Sets.".to_string());
                }
                if del_active_set && cfg.routing_sets.len() > 1 {
                    let removed = cfg.routing_sets.remove(cfg.selected_set_idx);
                    if cfg.selected_set_idx >= cfg.routing_sets.len() {
                        cfg.selected_set_idx = cfg.routing_sets.len() - 1;
                    }
                    outcome.save_note = Some(format!("Deleted Routing Set '{}'.", removed.name));
                }

                // Edit Active Set Details (Edit Mode only)
                if edit_mode {
                    let sec_node_snap = cfg.secondary_node.clone();
                    let linked_opts: Vec<(String, String)> = cfg
                        .routing_sets
                        .get(cfg.selected_set_idx)
                        .map(|s| {
                            s.profile_ids
                                .iter()
                                .filter_map(|pid| {
                                    cfg.find_profile(pid).map(|p| (p.id.clone(), p.swap_model_id()))
                                })
                                .collect()
                        })
                        .unwrap_or_default();

                    if let Some(s_mut) = cfg.routing_sets.get_mut(cfg.selected_set_idx) {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Name:");
                            pasteable_singleline(ui, &mut s_mut.name, 145.0, "");
                            ui.label("Router:");
                            egui::ComboBox::from_id_salt("active_set_mode")
                                .selected_text(if s_mut.mode == "llama_ini" {
                                    "models.ini"
                                } else {
                                    "llama-swap"
                                })
                                .width(96.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut s_mut.mode,
                                        "llama_swap".to_string(),
                                        "llama-swap (Multi-Engine)",
                                    );
                                    ui.selectable_value(
                                        &mut s_mut.mode,
                                        "llama_ini".to_string(),
                                        "llama.cpp models.ini",
                                    );
                                });
                            if s_mut.mode == "llama_ini" {
                                super::widgets::capsule_toggle_labeled(
                                    ui,
                                    pal,
                                    &mut s_mut.no_models_autoload,
                                    "No Autoload",
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Desc:");
                            pasteable_singleline(
                                ui,
                                &mut s_mut.description,
                                (left_workspace_w - 94.0).max(120.0),
                                "",
                            );
                        });

                        if s_mut.mode != "llama_ini" {
                            ui.add_space(4.0);
                            egui::CollapsingHeader::new(
                                egui::RichText::new(format!("Remote Peers (peers: {})", s_mut.peers.len()))
                                    .size(11.5)
                                    .strong()
                                    .color(pal.accent),
                            )
                            .id_salt(("cc_set_peers", &s_mut.id))
                            .default_open(!s_mut.peers.is_empty())
                            .show(ui, |ui| {
                                let mut del_peer: Option<usize> = None;
                                let mut peer_dirty = false;
                                for (pi, peer) in s_mut.peers.iter_mut().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        if super::widgets::capsule_toggle(ui, pal, &mut peer.enabled)
                                            .on_hover_text("Enable or disable this peer")
                                            .changed()
                                        {
                                            peer_dirty = true;
                                        }
                                        ui.label("Name:");
                                        if pasteable_singleline(ui, &mut peer.name, 95.0, "peer-node").lost_focus() {
                                            peer_dirty = true;
                                        }
                                        ui.label("Proxy:");
                                        if pasteable_singleline(ui, &mut peer.proxy, 165.0, "http://10.0.0.20:8080").lost_focus() {
                                            peer_dirty = true;
                                        }
                                        if super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Close,
                                            true,
                                            "Remove peer",
                                        )
                                        .clicked()
                                        {
                                            del_peer = Some(pi);
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Models:");
                                        let mut models_csv = peer.models.join(", ");
                                        if pasteable_singleline(ui, &mut models_csv, 190.0, "model-a, model-b").lost_focus() {
                                            peer.models = models_csv
                                                .split(',')
                                                .map(|s| s.trim().to_string())
                                                .filter(|s| !s.is_empty())
                                                .collect();
                                            peer_dirty = true;
                                        }
                                        ui.label("Key:");
                                        if pasteable_singleline(ui, &mut peer.api_key, 95.0, "optional").lost_focus() {
                                            peer_dirty = true;
                                        }
                                    });
                                    ui.separator();
                                }
                                if let Some(idx) = del_peer {
                                    s_mut.peers.remove(idx);
                                    peer_dirty = true;
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("+ Add Peer").clicked() {
                                        let n = s_mut.peers.len() + 1;
                                        s_mut.peers.push(SwapPeer {
                                            enabled: true,
                                            name: format!("peer-{n}"),
                                            proxy: "http://10.0.0.20:8080".to_string(),
                                            api_key: String::new(),
                                            models: Vec::new(),
                                        });
                                        peer_dirty = true;
                                    }
                                    let sec_host = sec_node_snap.host.trim();
                                    if !sec_host.is_empty() && sec_node_snap.peer_port > 0 {
                                        let btn_lbl = format!(
                                            "+ From {}",
                                            if sec_node_snap.label.trim().is_empty() {
                                                "Secondary Node"
                                            } else {
                                                sec_node_snap.label.trim()
                                            }
                                        );
                                        if ui
                                            .button(btn_lbl)
                                            .on_hover_text("Create a peer targeting the centralized Secondary Node's Host + Peer Port")
                                            .clicked()
                                        {
                                            let pname = slugify(if sec_node_snap.label.trim().is_empty() {
                                                "secondary-node"
                                            } else {
                                                sec_node_snap.label.trim()
                                            });
                                            let proxy = if sec_host.contains(':') && !sec_host.starts_with('[') {
                                                format!("http://[{sec_host}]:{}", sec_node_snap.peer_port)
                                            } else {
                                                format!("http://{sec_host}:{}", sec_node_snap.peer_port)
                                            };
                                            s_mut.peers.push(SwapPeer {
                                                enabled: true,
                                                name: pname,
                                                proxy,
                                                api_key: String::new(),
                                                models: Vec::new(),
                                            });
                                            peer_dirty = true;
                                        }
                                    }
                                });
                                if peer_dirty {
                                    outcome.save_note = Some("Updated Remote Peers.".to_string());
                                }
                            });

                            egui::CollapsingHeader::new(
                                egui::RichText::new(format!("Concurrent Groups (groups: {})", s_mut.concurrent_groups.len()))
                                    .size(11.5)
                                    .strong()
                                    .color(pal.accent),
                            )
                            .id_salt(("cc_set_groups", &s_mut.id))
                            .default_open(!s_mut.concurrent_groups.is_empty())
                            .show(ui, |ui| {
                                let mut del_grp: Option<usize> = None;
                                let mut grp_dirty = false;
                                for (gi, grp) in s_mut.concurrent_groups.iter_mut().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Group:");
                                        if pasteable_singleline(ui, &mut grp.name, 110.0, "concurrent").lost_focus() {
                                            grp_dirty = true;
                                        }
                                        if super::widgets::capsule_toggle_labeled(ui, pal, &mut grp.swap, "swap")
                                            .on_hover_text("false = keep members loaded concurrently; true = one member at a time.")
                                            .changed()
                                        {
                                            grp_dirty = true;
                                        }
                                        if super::widgets::capsule_toggle_labeled(ui, pal, &mut grp.exclusive, "exclusive")
                                            .on_hover_text("true = loading this group unloads other groups.")
                                            .changed()
                                        {
                                            grp_dirty = true;
                                        }
                                        if super::widgets::capsule_toggle_labeled(ui, pal, &mut grp.persistent, "persistent")
                                            .on_hover_text("true = other groups will not unload members of this group.")
                                            .changed()
                                        {
                                            grp_dirty = true;
                                        }
                                        if super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Close,
                                            true,
                                            "Remove group",
                                        )
                                        .clicked()
                                        {
                                            del_grp = Some(gi);
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new("Members:").size(10.5).color(pal.muted));
                                        for (pid, mkey) in &linked_opts {
                                            let is_mem = grp.members.iter().any(|m| m == pid || m == mkey);
                                            let pill = egui::Button::new(
                                                egui::RichText::new(mkey).size(10.5).color(if is_mem {
                                                    pal.accent_text
                                                } else {
                                                    pal.btn_idle_text
                                                }),
                                            )
                                            .fill(if is_mem { pal.accent } else { pal.btn_idle })
                                            .corner_radius(egui::CornerRadius::same(6));
                                            if ui.add(pill).clicked() {
                                                if is_mem {
                                                    grp.members.retain(|m| m != pid && m != mkey);
                                                } else {
                                                    grp.members.push(pid.clone());
                                                }
                                                grp_dirty = true;
                                            }
                                        }
                                    });
                                    ui.separator();
                                }
                                if let Some(idx) = del_grp {
                                    s_mut.concurrent_groups.remove(idx);
                                    grp_dirty = true;
                                }
                                if ui.button("+ Add Concurrent Group").clicked() {
                                    let n = s_mut.concurrent_groups.len() + 1;
                                    s_mut.concurrent_groups.push(SwapGroup {
                                        name: format!("concurrent-{n}"),
                                        swap: false,
                                        exclusive: false,
                                        persistent: false,
                                        members: Vec::new(),
                                    });
                                    grp_dirty = true;
                                }
                                if grp_dirty {
                                    outcome.save_note = Some("Updated Concurrent Groups.".to_string());
                                }
                            });
                        }
                    }
                }

                ui.add_space(5.0);

                // Linked Model Chips (click chip -> jumps straight to Family & Sub-Profile)
                let mut unlink_req: Option<usize> = None;
                let mut move_link_req: Option<(usize, usize)> = None;
                let mut jump_to_pid: Option<String> = None;

                let cur_selected_pid = cfg
                    .current_profile()
                    .map(|p| p.id.clone())
                    .unwrap_or_default();

                if let Some(active_set) = cfg.routing_sets.get(cfg.selected_set_idx).cloned() {
                    let default_pid = active_set
                        .profile_ids
                        .first()
                        .map(|s| s.as_str())
                        .unwrap_or("");
                    let effective_init_pid = active_set
                        .effective_initial_pid(
                            session_initial_pid.get(&active_set.id).map(|s| s.as_str()),
                        )
                        .unwrap_or("")
                        .to_string();
                    let session_overridden =
                        !effective_init_pid.is_empty() && effective_init_pid != default_pid;

                    if session_overridden {
                        let init_alias = cfg
                            .find_profile(&effective_init_pid)
                            .map(|p| p.swap_model_id())
                            .unwrap_or_else(|| effective_init_pid.clone());
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!(
                                        "Session 1st Load: {init_alias} (reverts to * Default on restart)"
                                    ))
                                    .size(10.5)
                                    .strong()
                                    .color(pal.accent),
                                )
                                .selectable(false),
                            );
                            if ui
                                .small_button("Reset 1st")
                                .on_hover_text("Restore saved * Default chip as 1st model to load.")
                                .clicked()
                            {
                                session_initial_pid.remove(&active_set.id);
                                *status_msg = format!(
                                    "Reset session 1st load for '{}' back to saved default.",
                                    active_set.name
                                );
                            }
                        });
                        ui.add_space(3.0);
                    }

                    let collisions = cfg.detect_rpc_peer_collisions(&active_set);
                    if !collisions.is_empty() {
                        let warn_col = if is_light {
                            egui::Color32::from_rgb(168, 98, 8)
                        } else {
                            egui::Color32::from_rgb(251, 191, 36)
                        };
                        for w in &collisions {
                            ui.label(
                                egui::RichText::new(format!("Warning: {w}"))
                                    .size(10.5)
                                    .strong()
                                    .color(warn_col),
                            );
                        }
                        ui.add_space(3.0);
                    }
                    if !edit_mode && !active_set.description.is_empty() {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&active_set.description)
                                    .size(11.0)
                                    .color(pal.muted),
                            )
                            .selectable(false),
                        );
                        ui.add_space(4.0);
                    }

                    egui::ScrollArea::vertical()
                        .id_salt("cc_routing_chips_scroll")
                        .max_height(135.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if active_set.profile_ids.is_empty() {
                                ui.label(
                                    egui::RichText::new("No profiles linked yet. Enable Edit Mode and click '+ Link' on any Sub-Profile below.")
                                        .size(11.0)
                                        .color(pal.muted),
                                );
                            } else {
                                let lcount = active_set.profile_ids.len();
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                    for (li, pid) in active_set.profile_ids.iter().enumerate() {
                                        let is_default = li == 0;
                                        let is_init = *pid == effective_init_pid;
                                        let rpc_is_up = rpc_online.unwrap_or(true)
                                            && cfg.secondary_node.rpc_endpoint().is_some();
                                        let (short_label, hover_tip, eng_lbl, chip_use_rpc, chip_strict, chip_pair_name) =
                                            match cfg.find_profile_with_group(pid) {
                                                Some((g, p)) => {
                                                    let role_hint = if is_default && is_init {
                                                        "Default startup model (loads 1st this session). Click to inspect."
                                                    } else if is_init {
                                                        "Session startup override (loads 1st on Launch Set; resets to * Default on restart)."
                                                    } else if is_default {
                                                        "Saved * Default startup model. Click to inspect & restore as 1st load for this session."
                                                    } else {
                                                        "Click to inspect & set as 1st model to load for this session (saved default unchanged)."
                                                    };
                                                    let pol = cfg.effective_rpc_policy(&p.single);
                                                    let twin_name = cfg
                                                        .resolve_paired_fallback(p)
                                                        .map(|fb| fb.name.clone());
                                                    let rpc_hint = if p.single.use_rpc {
                                                        if let Some(tn) = &twin_name {
                                                            let st = if rpc_is_up {
                                                                "Online -> using RPC profile"
                                                            } else {
                                                                "Offline -> auto-switching to Local twin"
                                                            };
                                                            format!(
                                                                "\nConnected Pair: {} \u{21C4} {} ({st})",
                                                                p.name, tn
                                                            )
                                                        } else {
                                                            let st = if rpc_is_up { "Online" } else { "Offline" };
                                                            format!(
                                                                "\nRPC Policy: {} (Secondary {st})",
                                                                pol.label()
                                                            )
                                                        }
                                                    } else {
                                                        String::new()
                                                    };
                                                    (
                                                        p.swap_model_id(),
                                                        format!(
                                                            "{} -> {} [{}]{rpc_hint}\n{role_hint}",
                                                            g.model_title,
                                                            p.name,
                                                            p.engine_badge_name()
                                                        ),
                                                        p.engine_badge_name().to_string(),
                                                        p.single.use_rpc,
                                                        pol == crate::config::ProfileRpcPolicy::Strict,
                                                        twin_name,
                                                    )
                                                }
                                                None => (
                                                    pid.clone(),
                                                    "Missing profile reference".to_string(),
                                                    "missing".to_string(),
                                                    false,
                                                    false,
                                                    None,
                                                ),
                                            };
                                        let ecol =
                                            engine_badge_color_for(&eng_lbl, &cfg.saved_engines);
                                        let is_cur = cur_selected_pid == *pid;
                                        let chip_spec = super::widgets::LinkedChipSpec {
                                            label: &short_label,
                                            engine_label: &eng_lbl,
                                            engine_color: ecol,
                                            is_default,
                                            is_init,
                                            is_selected: is_cur,
                                            edit_mode,
                                            use_rpc: chip_use_rpc,
                                            rpc_online: rpc_is_up,
                                            rpc_strict: chip_strict,
                                            has_pair: chip_pair_name.is_some(),
                                            hover_tip: &hover_tip,
                                        };

                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 3.0;
                                            if super::widgets::linked_model_chip(ui, pal, &chip_spec)
                                                .clicked()
                                            {
                                                jump_to_pid = Some(pid.clone());
                                            }
                                            if edit_mode {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                    if li > 0
                                                        && super::widgets::mini_icon_button(
                                                            ui,
                                                            pal,
                                                            super::widgets::MiniIcon::Left,
                                                            false,
                                                            "Move profile left",
                                                        )
                                                        .clicked()
                                                    {
                                                        move_link_req = Some((li, li - 1));
                                                    }
                                                    if li + 1 < lcount
                                                        && super::widgets::mini_icon_button(
                                                            ui,
                                                            pal,
                                                            super::widgets::MiniIcon::Right,
                                                            false,
                                                            "Move profile right",
                                                        )
                                                        .clicked()
                                                    {
                                                        move_link_req = Some((li, li + 1));
                                                    }
                                                    if super::widgets::mini_icon_button(
                                                        ui,
                                                        pal,
                                                        super::widgets::MiniIcon::Close,
                                                        true,
                                                        "Unlink profile from set",
                                                    )
                                                    .clicked()
                                                    {
                                                        unlink_req = Some(li);
                                                    }
                                                });
                                            }
                                        });
                                    }
                                });
                            }
                        });
                }

                if let Some(pid) = jump_to_pid
                    && let Some((gi, pi)) = cfg.find_profile_pos(&pid)
                {
                    cfg.selected_group_idx = gi;
                    cfg.selected_profile_idx = pi;
                    let mut is_default_pick = true;
                    let mut set_name = String::new();
                    if let Some(set) = cfg.routing_sets.get(cfg.selected_set_idx) {
                        set_name = set.name.clone();
                        if set.profile_ids.first().map(|s| s.as_str()) == Some(pid.as_str()) {
                            session_initial_pid.remove(&set.id);
                            is_default_pick = true;
                        } else {
                            session_initial_pid.insert(set.id.clone(), pid.clone());
                            is_default_pick = false;
                        }
                    }
                    if let Some(p) = cfg.groups.get(gi).and_then(|g| g.profiles.get(pi)) {
                        *status_msg = if is_default_pick {
                            format!(
                                "Selected '{}' — default 1st load for '{}'.",
                                p.name, set_name
                            )
                        } else {
                            format!(
                                "Session 1st load -> '{}' for '{}' (saved default unchanged; resets on restart).",
                                p.name, set_name
                            )
                        };
                    }
                }
                if let Some(li) = unlink_req
                    && let Some(set) = cfg.routing_sets.get_mut(cfg.selected_set_idx)
                {
                    let removed = set.profile_ids.remove(li);
                    if session_initial_pid.get(&set.id) == Some(&removed) {
                        session_initial_pid.remove(&set.id);
                    }
                    outcome.save_note = Some("Unlinked profile from Routing Set.".to_string());
                }
                if let Some((a, b)) = move_link_req
                    && let Some(set) = cfg.routing_sets.get_mut(cfg.selected_set_idx)
                {
                    set.profile_ids.swap(a, b);
                    if a == 0 || b == 0 {
                        session_initial_pid.remove(&set.id);
                    }
                    outcome.save_note =
                        Some("Reordered linked profiles in Routing Set.".to_string());
                }
            });


        },
    );

    outcome
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_model_groups_accordion(
    ui: &mut egui::Ui,
    width: f32,
    avail_height: f32,
    edit_mode: bool,
    pal: UiPalette,
    cfg: &mut StackConfig,
    saved_cfg: &mut StackConfig,
    drafts: &mut SidebarDrafts,
    scanned_models: &[String],
    status_msg: &mut String,
) -> SidebarOutcome {
    let mut outcome = SidebarOutcome::default();
    let is_light = cfg.theme_mode == ThemeMode::Light;
    let linked_col = if is_light {
        egui::Color32::from_rgb(14, 124, 78)
    } else {
        egui::Color32::from_rgb(52, 211, 153)
    };
    let pair_badge_col = if is_light {
        egui::Color32::from_rgb(8, 120, 145)
    } else {
        egui::Color32::from_rgb(34, 211, 238)
    };

    if let Some(open_i) = drafts.expanded_group_idx
        && open_i >= cfg.groups.len()
    {
        drafts.expanded_group_idx = None;
    }

    let active_links: Vec<String> = cfg
        .routing_sets
        .get(cfg.selected_set_idx)
        .map(|s| s.profile_ids.clone())
        .unwrap_or_default();

    elevated_card(ui, pal, None, |ui| {
        let inner_w = (width - 26.0).max(160.0);
        let inner_h = (avail_height - 18.0).max(140.0);
        let card_top = ui.cursor().top();
        let card_bottom = card_top + inner_h;
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);
        ui.set_min_height(inner_h);
        ui.set_max_height(inner_h);

                let hdr_col = if edit_mode { pal.edit_hl } else { pal.text };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("MODEL GROUPS")
                            .size(12.5)
                            .family(semibold_family())
                            .color(hdr_col),
                    )
                    .selectable(false),
                );

                ui.add_space(6.0);

                // Search filter bar
                ui.horizontal(|ui| {
                    pasteable_singleline(
                        ui,
                        &mut drafts.search_query,
                        (inner_w - 32.0).max(120.0),
                        "Search model groups or sub-profiles...",
                    );
                    if !drafts.search_query.is_empty()
                        && super::widgets::mini_icon_button(
                            ui,
                            pal,
                            super::widgets::MiniIcon::Close,
                            false,
                            "Clear search filter",
                        )
                        .clicked()
                    {
                        drafts.search_query.clear();
                    }
                });

                if edit_mode {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        pasteable_singleline(
                            ui,
                            &mut drafts.new_group_name,
                            (inner_w - 78.0).max(100.0),
                            "New Model Group...",
                        );
                        if ui.button("+ Group").clicked()
                            && !drafts.new_group_name.trim().is_empty()
                        {
                            let title = drafts.new_group_name.trim().to_string();
                            let uid = cfg.make_unique_profile_id(&title);
                            let default_prof = ModelProfile {
                                id: uid,
                                help_key: guess_help_key(&title, ""),
                                ..ModelProfile::default()
                            };
                            cfg.groups.push(ModelGroup {
                                model_title: title.clone(),
                                subtitle: "Custom GGUF Family".to_string(),
                                profiles: vec![default_prof],
                            });
                            let new_idx = cfg.groups.len() - 1;
                            cfg.selected_group_idx = new_idx;
                            cfg.selected_profile_idx = 0;
                            drafts.expanded_group_idx = Some(new_idx);
                            drafts.new_group_name.clear();
                            outcome.save_note = Some(format!("Added Model Group '{title}'."));
                        }
                    });
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                let mut swap_groups: Option<(usize, usize)> = None;
                let mut del_group_idx: Option<usize> = None;
                let mut select_prof: Option<(usize, usize)> = None;
                let mut toggle_link_pid: Option<String> = None;
                let mut swap_profs: Option<(usize, usize, usize)> = None;
                let mut dup_prof: Option<(usize, usize)> = None;
                let mut del_prof: Option<(usize, usize)> = None;
                let mut add_prof_for_group: Option<usize> = None;
                let mut import_for_group: Option<usize> = None;

                let filter_q = drafts.search_query.trim().to_string();
                let glen = cfg.groups.len();
                let mut matched_families = 0usize;
                let acc_scroll_h = (card_bottom - ui.cursor().top() - 2.0).max(80.0);

                egui::ScrollArea::vertical()
                    .id_salt("cc_accordion_groups_scroll")
                    .min_scrolled_height(acc_scroll_h)
                    .max_height(acc_scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for idx in 0..glen {
                            let title = cfg.groups[idx].model_title.clone();
                            let sub = cfg.groups[idx].subtitle.clone();
                            let count = cfg.groups[idx].profiles.len();
                            if !filter_q.is_empty()
                                && !cfg.groups[idx].profiles.iter().any(|p| {
                                    profile_matches_search(&title, &sub, p, &filter_q)
                                })
                            {
                                continue;
                            }
                            matched_families += 1;

                            let is_open = if !filter_q.is_empty() {
                                true
                            } else {
                                drafts.expanded_group_idx == Some(idx)
                            };
                            let is_selected_group = cfg.selected_group_idx == idx;

                            let (hdr_resp, open_t) = accordion_group_header(
                                ui,
                                pal,
                                ("grp", idx),
                                &title,
                                count,
                                is_open,
                                is_selected_group,
                            );

                            if hdr_resp.clicked() {
                                if drafts.expanded_group_idx == Some(idx) {
                                    drafts.expanded_group_idx = None;
                                } else {
                                    drafts.expanded_group_idx = Some(idx);
                                    if cfg.selected_group_idx != idx {
                                        cfg.selected_group_idx = idx;
                                        cfg.selected_profile_idx = 0;
                                        let _ = cfg.save();
                                        *saved_cfg = cfg.clone();
                                    }
                                }
                            }

                            if open_t > 0.01 {
                                let h_id = ui.make_persistent_id(("acc_grp_h", idx));
                                let est_h = (count as f32 * 56.0 + if edit_mode { 92.0 } else { 36.0 })
                                    .max(64.0);
                                let prev_h = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(h_id))
                                    .unwrap_or(est_h);

                                let mut render_children = |ui: &mut egui::Ui| {
                                    ui.add_space(3.0);
                                    let indent_w = (ui.available_width() - 8.0).max(130.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(6.0);
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(indent_w, 0.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.set_min_width(indent_w);
                                                ui.set_max_width(indent_w);
                                                recessed_subcard(ui, pal, |ui| {
                                                    ui.set_min_width((indent_w - 20.0).max(110.0));

                                                    if !sub.trim().is_empty() {
                                                        ui.horizontal(|ui| {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(&sub)
                                                                        .size(10.5)
                                                                        .color(pal.muted),
                                                                )
                                                                .truncate()
                                                                .selectable(false),
                                                            );
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    if ui
                                                                        .small_button("Import")
                                                                        .on_hover_text(
                                                                            "Import a portable profile (.toml) into this group",
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        import_for_group =
                                                                            Some(idx);
                                                                    }
                                                                },
                                                            );
                                                        });
                                                        ui.add_space(4.0);
                                                    }

                                                    if edit_mode {
                                                        ui.horizontal_wrapped(|ui| {
                                                            if ui
                                                                .add_enabled(
                                                                    idx > 0,
                                                                    egui::Button::new("^ Group")
                                                                        .min_size(egui::vec2(
                                                                            58.0, 20.0,
                                                                        )),
                                                                )
                                                                .clicked()
                                                            {
                                                                swap_groups = Some((idx, idx - 1));
                                                            }
                                                            if ui
                                                                .add_enabled(
                                                                    idx + 1 < glen,
                                                                    egui::Button::new("v Group")
                                                                        .min_size(egui::vec2(
                                                                            58.0, 20.0,
                                                                        )),
                                                                )
                                                                .clicked()
                                                            {
                                                                swap_groups = Some((idx, idx + 1));
                                                            }
                                                            if glen > 1 {
                                                                let del_col =
                                                                    egui::Color32::from_rgb(
                                                                        220, 38, 38,
                                                                    );
                                                                let del_b = if pal.is_oled {
                                                                    egui::Button::new(
                                                                        egui::RichText::new(
                                                                            "Del Group",
                                                                        )
                                                                        .size(11.0)
                                                                        .color(del_col),
                                                                    )
                                                                    .fill(egui::Color32::BLACK)
                                                                    .stroke(egui::Stroke::new(
                                                                        1.0, del_col,
                                                                    ))
                                                                } else {
                                                                    egui::Button::new(
                                                                        egui::RichText::new(
                                                                            "Del Group",
                                                                        )
                                                                        .size(11.0)
                                                                        .color(egui::Color32::WHITE),
                                                                    )
                                                                    .fill(egui::Color32::from_rgb(
                                                                        145, 32, 38,
                                                                    ))
                                                                };
                                                                if ui.add(del_b).clicked() {
                                                                    del_group_idx = Some(idx);
                                                                }
                                                            }
                                                        });
                                                        ui.add_space(4.0);
                                                        ui.horizontal(|ui| {
                                                            pasteable_singleline(
                                                                ui,
                                                                &mut drafts.new_profile_name,
                                                                (indent_w - 110.0).max(90.0),
                                                                "New sub-profile...",
                                                            );
                                                            if ui.button("+ Add").clicked()
                                                                && !drafts
                                                                    .new_profile_name
                                                                    .trim()
                                                                    .is_empty()
                                                            {
                                                                add_prof_for_group = Some(idx);
                                                            }
                                                        });
                                                        ui.add_space(4.0);
                                                        ui.separator();
                                                        ui.add_space(4.0);
                                                    }

                                                    let pair_labels: HashMap<String, String> = cfg
                                                        .groups[idx]
                                                        .profiles
                                                        .iter()
                                                        .filter_map(|p| {
                                                            cfg.resolve_paired_fallback(p)
                                                                .map(|twin| {
                                                                    (
                                                                        p.id.clone(),
                                                                        twin.name.clone(),
                                                                    )
                                                                })
                                                                .or_else(|| {
                                                                    cfg.find_rpc_partner_for_local(
                                                                        &p.id,
                                                                    )
                                                                    .map(|partner| {
                                                                        (
                                                                            p.id.clone(),
                                                                            partner.name.clone(),
                                                                        )
                                                                    })
                                                                })
                                                        })
                                                        .collect();

                                                    let plen = cfg.groups[idx].profiles.len();
                                                    for (pidx, p) in
                                                        cfg.groups[idx].profiles.iter().enumerate()
                                                    {
                                                        if !filter_q.is_empty()
                                                            && !profile_matches_search(
                                                                &title, &sub, p, &filter_q,
                                                            )
                                                        {
                                                            continue;
                                                        }
                                                        let is_sel = cfg.selected_group_idx == idx
                                                            && cfg.selected_profile_idx == pidx;
                                                        let pid = p.id.clone();
                                                        let pname = p.name.clone();
                                                        let prole = p.role_tag.clone();
                                                        let eng_badge =
                                                            p.engine_badge_name().to_string();
                                                        let eng_col = engine_badge_color_for(
                                                            &eng_badge,
                                                            &cfg.saved_engines,
                                                        );
                                                        let is_linked = active_links.contains(&pid);
                                                        let pair_name =
                                                            pair_labels.get(&pid).cloned();

                                                        let bar_col = if is_sel {
                                                            linked_col
                                                        } else {
                                                            pal.accent
                                                        };
                                                        let card_fill = if pal.is_oled {
                                                            egui::Color32::BLACK
                                                        } else if is_sel {
                                                            pal.item_sel_bg
                                                        } else {
                                                            pal.item_bg
                                                        };
                                                        let card_border = if is_sel {
                                                            bar_col
                                                        } else {
                                                            pal.item_border
                                                        };

                                                        let card_resp = egui::Frame::new()
                                                            .fill(card_fill)
                                                            .stroke(egui::Stroke::new(
                                                                if is_sel { 1.3 } else { 1.0 },
                                                                card_border,
                                                            ))
                                                            .corner_radius(egui::CornerRadius::same(7))
                                                            .inner_margin(egui::Margin {
                                                                left: 10,
                                                                right: 6,
                                                                top: 4,
                                                                bottom: 4,
                                                            })
                                                            .show(ui, |ui| {
                                                                ui.set_min_width(
                                                                    (indent_w - 40.0).max(120.0),
                                                                );
                                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        egui::RichText::new(&pname)
                                                                            .size(11.5)
                                                                            .family(semibold_family())
                                                                            .color(pal.text),
                                                                    )
                                                                    .wrap()
                                                                    .selectable(false),
                                                                );
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ghost_badge(
                                                                        ui, pal, eng_col, &eng_badge,
                                                                    );
                                                                    if p.single.use_rpc {
                                                                        ghost_badge(
                                                                            ui, pal, linked_col, "RPC",
                                                                        );
                                                                    }
                                                                    if is_linked {
                                                                        ghost_badge(
                                                                            ui,
                                                                            pal,
                                                                            linked_col,
                                                                            "In Set",
                                                                        );
                                                                    }
                                                                    if let Some(ref pn) = pair_name {
                                                                        ghost_badge(
                                                                            ui,
                                                                            pal,
                                                                            pair_badge_col,
                                                                            &format!("Paired: {pn}"),
                                                                        );
                                                                    }
                                                                });
                                                                if !prole.is_empty() {
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            egui::RichText::new(&prole)
                                                                                .size(10.5)
                                                                                .color(pal.muted),
                                                                        )
                                                                        .wrap()
                                                                        .selectable(false),
                                                                    );
                                                                }
                                                            });

                                                        if is_sel {
                                                            let r = card_resp.response.rect;
                                                            let bar = egui::Rect::from_min_max(
                                                                egui::pos2(r.left() + 3.0, r.top() + 5.0),
                                                                egui::pos2(
                                                                    r.left() + 6.0,
                                                                    r.bottom() - 5.0,
                                                                ),
                                                            );
                                                            ui.painter().rect_filled(
                                                                bar,
                                                                egui::CornerRadius::same(2),
                                                                bar_col,
                                                            );
                                                        }

                                                        let click_resp = ui.interact(
                                                            card_resp.response.rect,
                                                            ui.make_persistent_id((
                                                                "cc_acc_sub",
                                                                idx,
                                                                pidx,
                                                            )),
                                                            egui::Sense::click(),
                                                        );
                                                        if click_resp.clicked() {
                                                            select_prof = Some((idx, pidx));
                                                        }

                                                        if edit_mode {
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.add_space(6.0);
                                                                {
                                                                    let link_lbl = if is_linked {
                                                                        "Unlink"
                                                                    } else {
                                                                        "+ Link"
                                                                    };
                                                                    let link_btn = if pal.is_oled {
                                                                        let col = if is_linked {
                                                                            linked_col
                                                                        } else {
                                                                            pal.text
                                                                        };
                                                                        egui::Button::new(
                                                                            egui::RichText::new(
                                                                                link_lbl,
                                                                            )
                                                                            .size(10.5)
                                                                            .color(col),
                                                                        )
                                                                        .fill(egui::Color32::BLACK)
                                                                        .stroke(egui::Stroke::new(
                                                                            1.0,
                                                                            if is_linked {
                                                                                linked_col
                                                                            } else {
                                                                                pal.item_border
                                                                            },
                                                                        ))
                                                                    } else {
                                                                        let fill = if is_linked {
                                                                            egui::Color32::from_rgb(
                                                                                16, 125, 78,
                                                                            )
                                                                        } else {
                                                                            pal.btn_idle
                                                                        };
                                                                        egui::Button::new(
                                                                            egui::RichText::new(
                                                                                link_lbl,
                                                                            )
                                                                            .size(10.5)
                                                                            .color(contrast_on(
                                                                                fill,
                                                                            )),
                                                                        )
                                                                        .fill(fill)
                                                                    };
                                                                    if ui.add(link_btn).clicked() {
                                                                        toggle_link_pid =
                                                                            Some(pid.clone());
                                                                    }
                                                                    if ui
                                                                        .add_enabled(
                                                                            pidx > 0,
                                                                            egui::Button::new("^")
                                                                                .min_size(
                                                                                    egui::vec2(
                                                                                        22.0, 18.0,
                                                                                    ),
                                                                                ),
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        swap_profs = Some((
                                                                            idx,
                                                                            pidx,
                                                                            pidx - 1,
                                                                        ));
                                                                    }
                                                                    if ui
                                                                        .add_enabled(
                                                                            pidx + 1 < plen,
                                                                            egui::Button::new("v")
                                                                                .min_size(
                                                                                    egui::vec2(
                                                                                        22.0, 18.0,
                                                                                    ),
                                                                                ),
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        swap_profs = Some((
                                                                            idx,
                                                                            pidx,
                                                                            pidx + 1,
                                                                        ));
                                                                    }
                                                                    if ui
                                                                        .small_button("Dup")
                                                                        .clicked()
                                                                    {
                                                                        dup_prof =
                                                                            Some((idx, pidx));
                                                                    }
                                                                    if plen > 1 {
                                                                        let del_col =
                                                                            egui::Color32::from_rgb(
                                                                                220, 38, 38,
                                                                            );
                                                                        let del_b = if pal.is_oled {
                                                                            egui::Button::new(
                                                                                egui::RichText::new(
                                                                                    "Del",
                                                                                )
                                                                                .size(10.5)
                                                                                .color(del_col),
                                                                            )
                                                                            .fill(
                                                                                egui::Color32::BLACK,
                                                                            )
                                                                            .stroke(
                                                                                egui::Stroke::new(
                                                                                    1.0, del_col,
                                                                                ),
                                                                            )
                                                                        } else {
                                                                            egui::Button::new(
                                                                                egui::RichText::new(
                                                                                    "Del",
                                                                                )
                                                                                .size(10.5)
                                                                                .color(
                                                                                    egui::Color32::WHITE,
                                                                                ),
                                                                            )
                                                                            .fill(
                                                                                egui::Color32::from_rgb(
                                                                                    145, 32, 38,
                                                                                ),
                                                                            )
                                                                        };
                                                                        if ui.add(del_b).clicked() {
                                                                            del_prof =
                                                                                Some((idx, pidx));
                                                                        }
                                                                    }
                                                                }
                                                            });
                                                        }
                                                        ui.add_space(3.0);
                                                    }
                                                });
                                            },
                                        );
                                    });
                                };

                                let _ = (h_id, prev_h);
                                if open_t > 0.15 {
                                    render_children(ui);
                                }
                            }
                            ui.add_space(4.0);
                        }

                        if !filter_q.is_empty() && matched_families == 0 {
                            ui.label(
                                egui::RichText::new("No matching groups or sub-profiles.")
                                    .size(11.0)
                                    .color(pal.muted),
                            );
                        }
                    });

                // Apply deferred mutations cleanly outside borrow loops
                if let Some((gi, pi)) = select_prof {
                    cfg.selected_group_idx = gi;
                    cfg.selected_profile_idx = pi;
                }
                if let Some(gi) = add_prof_for_group {
                    let g_title = cfg
                        .groups
                        .get(gi)
                        .map(|g| g.model_title.clone())
                        .unwrap_or_default();
                    let pname = drafts.new_profile_name.trim().to_string();
                    let new_id = cfg.make_unique_profile_id(&format!("{g_title}-{pname}"));
                    if let Some(grp) = cfg.groups.get_mut(gi) {
                        let mut base = grp
                            .profiles
                            .get(cfg.selected_profile_idx)
                            .cloned()
                            .unwrap_or_default();
                        base.id = new_id;
                        base.name = pname.clone();
                        grp.profiles.push(base);
                        cfg.selected_group_idx = gi;
                        cfg.selected_profile_idx = grp.profiles.len() - 1;
                        drafts.new_profile_name.clear();
                        outcome.save_note = Some(format!("Added sub-profile '{pname}'."));
                    }
                }
                if let Some(gi) = import_for_group
                    && let Some(path) = file_dialog_in("")
                        .add_filter("Profile TOML", &["toml", "TOML"])
                        .pick_file()
                {
                    let g_title = cfg
                        .groups
                        .get(gi)
                        .map(|g| g.model_title.clone())
                        .unwrap_or_default();
                    match std::fs::read_to_string(&path) {
                        Ok(raw) => match ModelProfile::from_portable_toml(&raw, scanned_models) {
                            Ok(mut imported) => {
                                let seed = if imported.name.trim().is_empty() {
                                    "imported-profile".to_string()
                                } else {
                                    format!("{g_title}-{}", imported.name)
                                };
                                imported.id = cfg.make_unique_profile_id(&seed);
                                let imported_name = imported.name.clone();
                                if let Some(grp) = cfg.groups.get_mut(gi) {
                                    grp.profiles.push(imported);
                                    cfg.selected_group_idx = gi;
                                    cfg.selected_profile_idx = grp.profiles.len() - 1;
                                    outcome.save_note = Some(format!(
                                        "Imported profile '{imported_name}' into '{g_title}'."
                                    ));
                                }
                            }
                            Err(e) => {
                                *status_msg = format!("Profile import failed: {e}");
                            }
                        },
                        Err(e) => {
                            *status_msg = format!("Failed reading file: {e}");
                        }
                    }
                }
                if let Some(pid) = toggle_link_pid
                    && let Some(set) = cfg.routing_sets.get_mut(cfg.selected_set_idx)
                {
                    if let Some(pos) = set.profile_ids.iter().position(|x| x == &pid) {
                        set.profile_ids.remove(pos);
                        outcome.save_note =
                            Some("Unlinked sub-profile from active Routing Set.".to_string());
                    } else {
                        set.profile_ids.push(pid);
                        outcome.save_note =
                            Some("Linked sub-profile to active Routing Set.".to_string());
                    }
                }
                if let Some((a, b)) = swap_groups {
                    cfg.groups.swap(a, b);
                    if cfg.selected_group_idx == a {
                        cfg.selected_group_idx = b;
                    } else if cfg.selected_group_idx == b {
                        cfg.selected_group_idx = a;
                    }
                    if drafts.expanded_group_idx == Some(a) {
                        drafts.expanded_group_idx = Some(b);
                    } else if drafts.expanded_group_idx == Some(b) {
                        drafts.expanded_group_idx = Some(a);
                    }
                    outcome.save_note = Some("Reordered Model Groups and saved.".to_string());
                }
                if let Some(di) = del_group_idx
                    && cfg.groups.len() > 1
                {
                    let removed = cfg.groups.remove(di);
                    let removed_ids: Vec<String> =
                        removed.profiles.iter().map(|p| p.id.clone()).collect();
                    for s in &mut cfg.routing_sets {
                        s.profile_ids.retain(|id| !removed_ids.contains(id));
                    }
                    if cfg.selected_group_idx >= cfg.groups.len() {
                        cfg.selected_group_idx = cfg.groups.len() - 1;
                    }
                    cfg.selected_profile_idx = 0;
                    drafts.expanded_group_idx = None;
                    outcome.save_note =
                        Some(format!("Deleted Model Group '{}'.", removed.model_title));
                }
                if let Some((gi, a, b)) = swap_profs
                    && let Some(grp) = cfg.groups.get_mut(gi)
                {
                    grp.profiles.swap(a, b);
                    if cfg.selected_group_idx == gi {
                        if cfg.selected_profile_idx == a {
                            cfg.selected_profile_idx = b;
                        } else if cfg.selected_profile_idx == b {
                            cfg.selected_profile_idx = a;
                        }
                    }
                    outcome.save_note = Some("Reordered sub-profiles and saved.".to_string());
                }
                if let Some((gi, di)) = dup_prof
                    && let Some(orig) = cfg
                        .groups
                        .get(gi)
                        .and_then(|g| g.profiles.get(di))
                        .cloned()
                {
                    let new_id = cfg.make_unique_profile_id(&format!("{}-copy", orig.id));
                    let mut copy = orig;
                    copy.id = new_id;
                    copy.name = format!("{} (Copy)", copy.name);
                    if let Some(grp) = cfg.groups.get_mut(gi) {
                        grp.profiles.insert(di + 1, copy);
                        cfg.selected_group_idx = gi;
                        cfg.selected_profile_idx = di + 1;
                        outcome.save_note = Some("Duplicated sub-profile.".to_string());
                    }
                }
                if let Some((gi, di)) = del_prof {
                    let mut removed_info: Option<(String, String)> = None;
                    if let Some(grp) = cfg.groups.get_mut(gi)
                        && grp.profiles.len() > 1
                    {
                        let removed = grp.profiles.remove(di);
                        removed_info = Some((removed.id, removed.name));
                        if cfg.selected_group_idx == gi
                            && cfg.selected_profile_idx >= grp.profiles.len()
                        {
                            cfg.selected_profile_idx = grp.profiles.len() - 1;
                        }
                    }
                    if let Some((rid, rname)) = removed_info {
                        for s in &mut cfg.routing_sets {
                            s.profile_ids.retain(|x| x != &rid);
                        }
                        outcome.save_note = Some(format!("Deleted sub-profile '{rname}'."));
                    }
                }
            });

    outcome
}