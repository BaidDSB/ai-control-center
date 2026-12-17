//! MODULE: src/ui/views/header_telemetry.rs
//! OWNS: Exact v1.9.0 Strip 2 (Dual Total/LLM VRAM bars & compact numbers for Primary+Secondary, PP/TG & Tools).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit
//! INVARIANTS: Both Primary and Secondary collapse to compact numbers cleanly; zero label/bar overlap.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::ui::kit::{
    Palette, blend_color, compact_strip_card, contrast_text_on, dual_vram_meter,
    elevated_card_frame, semibold_family, speed_telemetry_stack, status_dot_pill_btn,
    telemetry_meter, telemetry_numbers_stack,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

#[cfg(feature = "plus")]
use crate::config::{NodeRole, RpcBackendKind, SecondaryMode};
#[cfg(feature = "plus")]
use crate::ui::kit::strip_button_colored;

pub(super) fn draw_telemetry_strip(ui: &mut Ui, hdr_w: f32, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let allow_spark = state.cfg.ui.show_vram_sparkline;
    ui.allocate_ui_with_layout(Vec2::new(hdr_w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_min_width(hdr_w);
        ui.set_max_width(hdr_w);
        compact_strip_card(ui, pal, None, |ui| {
            let h_in = (hdr_w - 22.0).max(240.0);
            ui.set_min_width(h_in);
            ui.set_max_width(h_in);

            #[cfg(feature = "plus")]
            let has_rem = state.remote_status.as_ref().is_some_and(|r| r.vram_total_mib > 0 || r.vram_used_mib > 0);
            #[cfg(not(feature = "plus"))]
            let has_rem = false;
            let compact_nums = h_in < 880.0 || (has_rem && h_in < 1220.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.5);

                let g = &state.gpu;
                if g.total_mib > 0 || g.used_mib > 0 {
                    let extra = g.extra_active_gpus();
                    let prefix = if extra.is_empty() { "Total VRAM" } else { "GPU0 Total" };
                    let tot_val = if g.total_mib > 0 { format!("{:.1}/{:.1} GB", g.used_gb(), g.total_gb()) } else { format!("{:.1} GB", g.used_gb()) };
                    let llm_val = format!("{:.1} GB", g.llm_gb());
                    let tip = format!(
                        "{}\nTotal VRAM: {} / {} MiB ({:.1} / {:.1} GB)\nLLM: {} MiB ({:.1} GB)\nOS / Other: {:.1} GB\nShared GPU: {:.1} / {:.1} GB\nSystem RAM: {:.1} / {:.1} GB",
                        if g.name.is_empty() { state.patch.effective_hardware_label() } else { g.name.as_str() },
                        g.used_mib, g.total_mib, g.used_gb(), g.total_gb(),
                        g.llm_vram_mib, g.llm_gb(), g.os_other_gb(),
                        g.shared_used_gb(), g.shared_total_gb(),
                        g.sys_ram_used_mib as f64 / 1024.0, g.sys_ram_total_mib as f64 / 1024.0
                    );
                    let has_sh = g.shared_total_mib > 0 || g.shared_used_mib > 0;
                    let sh_val = if g.shared_total_mib > 0 { format!("{:.1}/{:.1} GB", g.shared_used_gb(), g.shared_total_gb()) } else { format!("{:.1} GB", g.shared_used_gb()) };

                    if compact_nums {
                        telemetry_numbers_stack(ui, pal, prefix, &tot_val, g.usage_ratio() as f32, &llm_val, g.llm_vram_mib, has_sh.then_some(sh_val.as_str()), &tip);
                    } else {
                        dual_vram_meter(ui, pal, prefix, &tot_val, g.usage_ratio() as f32, &llm_val, g.llm_usage_ratio() as f32, g.llm_vram_mib, 156.0, allow_spark.then_some(&state.vram_history), &tip);
                        if has_sh {
                            let sh_ratio = if g.shared_total_mib > 0 { g.shared_used_mib as f32 / g.shared_total_mib as f32 } else { g.shared_used_mib as f32 / 4096.0 };
                            telemetry_meter(ui, pal, "Shared", &sh_val, sh_ratio, 134.0, allow_spark.then_some(&state.shared_history), &tip);
                        }
                    }

                    for d in extra {
                        let d_val = if d.total_mib > 0 { format!("{:.1}/{:.1} GB", d.used_mib as f64 / 1024.0, d.total_mib as f64 / 1024.0) } else { format!("{:.1} GB", d.used_mib as f64 / 1024.0) };
                        let d_ratio = if d.total_mib > 0 { d.used_mib as f32 / d.total_mib as f32 } else { 0.0 };
                        telemetry_meter(ui, pal, &format!("GPU{}", d.index), &d_val, d_ratio, 122.0, None, &tip);
                    }
                } else {
                    ui.add(egui::Label::new(RichText::new("GPU Telemetry: Idle").size(11.5).color(pal.text_muted)).selectable(false));
                }

                if state.procs.backend {
                    let sp = &state.process.speed.metrics;
                    speed_telemetry_stack(ui, pal, sp.pp_tps, sp.tg_tps, sp.active, "Primary");
                }

                #[cfg(feature = "plus")]
                let handled_lan = draw_plus_lan_zone(ui, state, pal, compact_nums, actions);
                #[cfg(not(feature = "plus"))]
                let handled_lan = false;

                if !handled_lan && let Some(ep) = state.cfg.secondary.rpc_endpoint() {
                    ui.separator();
                    let active = state.should_lock_secondary_rpc();
                    let online = state.rpc_online == Some(true);
                    let lbl = if active { "RPC: Active" } else if online { "RPC: Online" } else { "RPC: Offline" };
                    let col = if active || online { pal.success } else { pal.text_muted };
                    if status_dot_pill_btn(ui, pal, lbl, active || online, col, &format!("Secondary RPC: {ep} (click to probe)")).clicked() {
                        actions.push(AppAction::ProbeRpcOnce);
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    draw_tools_popover(ui, state, pal, actions);
                });
            });
        });
    });
}

#[cfg(feature = "plus")]
fn short_node_tag(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("secondary node") {
        return "Sec".to_string();
    }
    let first = t.split_whitespace().next().unwrap_or(t);
    first.chars().take(7).collect()
}

#[cfg(feature = "plus")]
fn draw_secondary_local_zone(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) -> bool {
    let mode = if state.procs.rpc_server {
        SecondaryMode::Rpc
    } else if state.procs.backend {
        SecondaryMode::Peer
    } else {
        SecondaryMode::Standby
    };
    let locked = state.secondary_server.as_ref().is_some_and(|s| s.is_rpc_locked());
    let active_be = state.cfg.secondary.active_rpc_backend;
    let avail = state.cfg.secondary.available_rpc_backends();
    let has_llama = avail.contains(&RpcBackendKind::LlamaCpp);
    let has_ik = avail.contains(&RpcBackendKind::IkLlama);
    let l_on = mode == SecondaryMode::Rpc && active_be == RpcBackendKind::LlamaCpp;
    let i_on = mode == SecondaryMode::Rpc && active_be == RpcBackendKind::IkLlama;

    ui.separator();
    ui.label(RichText::new("Mode:").size(11.0).family(semibold_family()).color(pal.text_muted));

    if ui.add_enabled(!locked, |ui: &mut Ui| strip_button_colored(ui, pal, "Standby", mode == SecondaryMode::Standby, pal.accent))
        .on_hover_text("Stop local backend and RPC worker (0 MB LLM VRAM).")
        .clicked()
        && mode != SecondaryMode::Standby
    {
        actions.push(AppAction::LanSetStandby);
    }

    if ui.add_enabled(!locked, |ui: &mut Ui| strip_button_colored(ui, pal, "Peer", mode == SecondaryMode::Peer, Color32::from_rgb(14, 116, 144)))
        .on_hover_text("Serve active Routing Set on Peer port for Primary / LAN clients.")
        .clicked()
        && mode != SecondaryMode::Peer
    {
        actions.push(AppAction::LanSetPeer(None));
    }

    let llama_tip = if has_llama {
        "Start local llama.cpp ggml-rpc-server worker."
    } else {
        "Set llama.cpp RPC Exe in Setup -> LAN & Nodes to enable."
    };
    if ui.add_enabled(!locked || l_on, |ui: &mut Ui| strip_button_colored(ui, pal, if locked && l_on { "RPC: llama [Locked]" } else { "RPC: llama" }, l_on, Color32::from_rgb(16, 125, 78)))
        .on_hover_text(llama_tip)
        .clicked()
        && !l_on
    {
        actions.push(AppAction::LanSetRpc(RpcBackendKind::LlamaCpp));
    }

    let ik_tip = if has_ik {
        "Start local ik_llama.cpp rpc-server worker."
    } else {
        "Set ik_llama RPC Exe in Setup -> LAN & Nodes to enable."
    };
    if ui.add_enabled(!locked || i_on, |ui: &mut Ui| strip_button_colored(ui, pal, if locked && i_on { "RPC: ik [Locked]" } else { "RPC: ik" }, i_on, Color32::from_rgb(14, 116, 100)))
        .on_hover_text(ik_tip)
        .clicked()
        && !i_on
    {
        actions.push(AppAction::LanSetRpc(RpcBackendKind::IkLlama));
    }
    true
}

#[cfg(feature = "plus")]
fn draw_plus_lan_zone(ui: &mut Ui, state: &AppState, pal: &Palette, compact_nums: bool, actions: &mut Vec<AppAction>) -> bool {
    if state.cfg.secondary.role == NodeRole::Secondary {
        return draw_secondary_local_zone(ui, state, pal, actions);
    }
    if state.cfg.secondary.role != NodeRole::Primary || state.cfg.secondary.host.trim().is_empty() { return false; }
    let sec_name = if state.cfg.secondary.label.trim().is_empty() { "Secondary" } else { state.cfg.secondary.label.trim() };
    let short_sec = short_node_tag(sec_name);

    if let Some(ref rem) = state.remote_status {
        if rem.vram_total_mib > 0 || rem.vram_used_mib > 0 {
            ui.separator();
            let ratio = if rem.vram_total_mib > 0 { rem.vram_used_mib as f32 / rem.vram_total_mib as f32 } else { 0.0 };
            let llm_r = if rem.vram_total_mib > 0 { rem.llm_vram_mib as f32 / rem.vram_total_mib as f32 } else { 0.0 };
            let v_val = format!("{:.1}/{:.1} GB", rem.vram_used_mib as f64 / 1024.0, rem.vram_total_mib as f64 / 1024.0);
            let l_val = format!("{:.1} GB", rem.llm_vram_mib as f64 / 1024.0);
            let os_gb = rem.vram_used_mib.saturating_sub(rem.llm_vram_mib) as f64 / 1024.0;
            let has_sh = rem.shared_total_mib > 0 || rem.shared_used_mib > 0;
            let sh_val = if rem.shared_total_mib > 0 { format!("{:.1}/{:.1} GB", rem.shared_used_mib as f64 / 1024.0, rem.shared_total_mib as f64 / 1024.0) } else { format!("{:.1} GB", rem.shared_used_mib as f64 / 1024.0) };
            let tip = format!("{sec_name} ({})\nTotal VRAM: {v_val}\nLLM: {l_val}\nOS / Other: {os_gb:.1} GB\nShared GPU: {sh_val}", rem.gpu_name);
            let rem_lbl = format!("{short_sec} VRAM");

            if compact_nums {
                telemetry_numbers_stack(ui, pal, &rem_lbl, &v_val, ratio, &l_val, rem.llm_vram_mib, has_sh.then_some(sh_val.as_str()), &tip);
            } else {
                dual_vram_meter(ui, pal, &rem_lbl, &v_val, ratio, &l_val, llm_r, rem.llm_vram_mib, 156.0, None, &tip);
                if has_sh {
                    let sh_r = if rem.shared_total_mib > 0 { rem.shared_used_mib as f32 / rem.shared_total_mib as f32 } else { rem.shared_used_mib as f32 / 4096.0 };
                    telemetry_meter(ui, pal, "Shared", &sh_val, sh_r, 126.0, None, &tip);
                }
            }
            if rem.mode == SecondaryMode::Peer {
                speed_telemetry_stack(ui, pal, rem.pp_tps, rem.tg_tps, false, &format!("{sec_name} Peer"));
            }
        }
        ui.separator();
        let locked = rem.rpc_locked || state.should_lock_secondary_rpc();
        ui.label(RichText::new(format!("{short_sec}:")).size(11.0).family(semibold_family()).color(pal.text_muted))
            .on_hover_text(sec_name);
        if ui.add_enabled(!locked, |ui: &mut Ui| strip_button_colored(ui, pal, "Standby", rem.mode == SecondaryMode::Standby, pal.accent)).clicked() && rem.mode != SecondaryMode::Standby {
            actions.push(AppAction::LanSetStandby);
        }
        let peer_lbl = if rem.mode == SecondaryMode::Peer && !rem.loaded_model_alias.is_empty() { format!("Peer: {}", rem.loaded_model_alias) } else { "Peer".to_string() };
        if ui.add_enabled(!locked, |ui: &mut Ui| strip_button_colored(ui, pal, &peer_lbl, rem.mode == SecondaryMode::Peer, Color32::from_rgb(14, 116, 144))).clicked() && rem.mode != SecondaryMode::Peer {
            actions.push(AppAction::LanSetPeer(None));
        }
        if rem.mode == SecondaryMode::Peer && !rem.available_aliases.is_empty() {
            let pick_lbl = if rem.loaded_model_alias.is_empty() { "Load..." } else { "Swap..." };
            egui::ComboBox::from_id_salt("hdr_sec_peer_load_combo").width(86.0).selected_text(pick_lbl).show_ui(ui, |ui| {
                for alias in &rem.available_aliases {
                    if ui.selectable_label(alias == &rem.loaded_model_alias, alias).clicked() {
                        actions.push(AppAction::LanPeerLoad(alias.clone()));
                    }
                }
            });
        }
        let has_ik = rem.available_rpc_backends.contains(&RpcBackendKind::IkLlama) || rem.rpc_backend == RpcBackendKind::IkLlama;
        if has_ik {
            let l_on = rem.mode == SecondaryMode::Rpc && rem.rpc_backend == RpcBackendKind::LlamaCpp;
            let i_on = rem.mode == SecondaryMode::Rpc && rem.rpc_backend == RpcBackendKind::IkLlama;
            if ui.add_enabled(!locked || l_on, |ui: &mut Ui| strip_button_colored(ui, pal, if locked && l_on { "RPC: llama [Locked]" } else { "RPC: llama" }, l_on, Color32::from_rgb(16, 125, 78))).clicked() && !l_on {
                actions.push(AppAction::LanSetRpc(RpcBackendKind::LlamaCpp));
            }
            if ui.add_enabled(!locked || i_on, |ui: &mut Ui| strip_button_colored(ui, pal, if locked && i_on { "RPC: ik [Locked]" } else { "RPC: ik" }, i_on, Color32::from_rgb(14, 116, 100))).clicked() && !i_on {
                actions.push(AppAction::LanSetRpc(RpcBackendKind::IkLlama));
            }
        } else {
            let r_on = rem.mode == SecondaryMode::Rpc;
            if strip_button_colored(ui, pal, if locked && r_on { "RPC [Locked]" } else { "RPC" }, r_on, Color32::from_rgb(16, 125, 78)).clicked() && !r_on {
                actions.push(AppAction::LanSetRpc(RpcBackendKind::LlamaCpp));
            }
        }
    } else {
        ui.separator();
        let off_btn = egui::Button::new(
            RichText::new(format!("{sec_name}: Offline")).size(11.0).family(semibold_family()).color(contrast_text_on(pal.btn_idle)),
        )
        .fill(pal.btn_idle)
        .corner_radius(CornerRadius::same(14));
        if ui.add(off_btn).on_hover_text("Click to re-check Secondary LAN Control Port (GET /status).").clicked() {
            actions.push(AppAction::LanTestDualPort);
        }
    }
    true
}

fn tools_dropdown_btn(ui: &mut Ui, pal: &Palette, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(64.0, 21.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled { Color32::BLACK } else if open { blend_color(pal.bg_card, pal.accent, 0.16) } else if hovered { pal.bg_hover } else { pal.btn_idle };
        let border = if open || hovered { pal.accent } else { pal.item_border };
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
        ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(if open || hovered { 1.25 } else { 1.0 }, border), StrokeKind::Inside);
        let tc = if open { pal.accent } else if hovered || pal.is_oled { pal.text_primary } else { pal.btn_idle_text };
        let g = ui.painter().layout_no_wrap("Tools".to_string(), egui::FontId::new(10.5, semibold_family()), tc);
        ui.painter().galley(egui::pos2(rect.left() + 10.0, rect.center().y - g.size().y * 0.5), g, tc);
        let ac = if pal.is_light && contrast_text_on(pal.accent) != Color32::WHITE { blend_color(Color32::from_rgb(36, 32, 27), pal.accent, 0.70) } else { pal.accent };
        let (cx, cy) = (rect.right() - 13.0, rect.center().y);
        let pts = if open {
            vec![egui::pos2(cx, cy - 3.5), egui::pos2(cx - 4.5, cy + 3.0), egui::pos2(cx + 4.5, cy + 3.0)]
        } else {
            vec![egui::pos2(cx - 4.5, cy - 2.5), egui::pos2(cx + 4.5, cy - 2.5), egui::pos2(cx, cy + 4.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(pts, ac, Stroke::NONE));
    }
    resp
}

fn draw_tools_popover(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let pop_id = ui.make_persistent_id("hdr_v19_tools_pop");
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(pop_id).unwrap_or(false));
    let btn = tools_dropdown_btn(ui, pal, open);
    if btn.clicked() { open = !open; }
    if open {
        let pos = egui::pos2((btn.rect.right() - 198.0).max(8.0), btn.rect.bottom() + 4.0);
        let area = egui::Area::new(pop_id.with("area")).order(egui::Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
            elevated_card_frame(pal).show(ui, |ui| {
                let sz = Vec2::new(184.0, 24.0);
                ui.set_min_width(sz.x);
                if ui.add_sized(sz, egui::Button::new("Open Browser")).clicked() { actions.push(AppAction::OpenFrontendBrowser); open = false; }
                let swap_on = state.procs.backend && state.swap_running.is_some();
                if ui.add_enabled(swap_on, egui::Button::new("Swap /ui").min_size(sz)).clicked() { actions.push(AppAction::OpenSwapUi); open = false; }
                #[cfg(feature = "plus")]
                if !state.cfg.plus.quick_scripts.is_empty() {
                    ui.separator();
                    for (idx, sc) in state.cfg.plus.quick_scripts.iter().enumerate() {
                        if ui.add_sized(sz, egui::Button::new(&sc.label)).clicked() { actions.push(AppAction::RunQuickScript(idx)); open = false; }
                    }
                }
            });
        });
        if ui.input(|i| i.pointer.any_click()) && !btn.hovered() && !area.response.hovered() { open = false; }
    }
    ui.data_mut(|d| d.insert_temp(pop_id, open));
}