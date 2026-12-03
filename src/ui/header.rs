use super::console::{console_notifier, llama_vp_id, owu_vp_id};
use super::fonts::semibold_family;
use super::nav::hamburger_toggle_button;
use super::theme::{blend_color, contrast_on, UiPalette};
use super::widgets::{ghost_badge, status_dot_pill, telemetry_meter};
use super::{effective_app_title, ControlCenterApp};
#[cfg(feature = "plus")]
use crate::config::ThemeMode;
use crate::platform;
use crate::runtime::{
    launch_mcpo, launch_open_webui, launch_routing_set_detailed, run_bat_file,
    start_companion_service, stop_companion_service, stop_tracked_backend, stop_tracked_frontend,
    stop_tracked_mcpo, ProcStatus,
};
use eframe::egui;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn compact_strip_card(
    ui: &mut egui::Ui,
    pal: UiPalette,
    border_override: Option<egui::Color32>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let border = border_override.unwrap_or(pal.card_border);
    let shadow = if pal.is_oled {
        egui::Shadow::NONE
    } else {
        egui::Shadow {
            offset: [0, 1],
            blur: 6,
            spread: 0,
            color: pal.shadow_color,
        }
    };
    let resp = egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::symmetric(9, 4))
        .shadow(shadow)
        .show(ui, add_contents);

    if !pal.is_oled {
        let r = resp.response.rect;
        let y = r.top() + 1.0;
        ui.painter().line_segment(
            [egui::pos2(r.left() + 9.0, y), egui::pos2(r.right() - 9.0, y)],
            egui::Stroke::new(1.0, pal.card_top_hl),
        );
    }
}

fn tools_dropdown_button(ui: &mut egui::Ui, pal: UiPalette, open: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(64.0, 21.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if pal.is_oled {
            egui::Color32::BLACK
        } else if open {
            blend_color(pal.card_bg, pal.accent, 0.16)
        } else if hovered {
            pal.row_hover
        } else {
            pal.btn_idle
        };
        let border = if open || hovered {
            pal.accent
        } else {
            pal.item_border
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), fill);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(6),
            egui::Stroke::new(if open || hovered { 1.25 } else { 1.0 }, border),
            egui::StrokeKind::Inside,
        );

        let txt_col = if open {
            pal.accent
        } else if hovered || pal.is_oled {
            pal.text
        } else {
            pal.btn_idle_text
        };
        let g = ui.painter().layout_no_wrap(
            "Tools".to_string(),
            egui::FontId::new(10.5, semibold_family()),
            txt_col,
        );
        let tx = rect.left() + 10.0;
        let ty = rect.center().y - g.size().y * 0.5;
        ui.painter().galley(egui::pos2(tx, ty), g, txt_col);

        let arrow_col = if pal.is_light && contrast_on(pal.accent) != egui::Color32::WHITE {
            blend_color(egui::Color32::from_rgb(36, 32, 27), pal.accent, 0.70)
        } else {
            pal.accent
        };
        let cx = rect.right() - 13.0;
        let cy = rect.center().y;
        let pts = if open {
            vec![
                egui::pos2(cx, cy - 3.5),
                egui::pos2(cx - 4.5, cy + 3.0),
                egui::pos2(cx + 4.5, cy + 3.0),
            ]
        } else {
            vec![
                egui::pos2(cx - 4.5, cy - 2.5),
                egui::pos2(cx + 4.5, cy - 2.5),
                egui::pos2(cx, cy + 4.0),
            ]
        };
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, arrow_col, egui::Stroke::NONE));
    }
    resp
}

fn strip_button(
    pal: UiPalette,
    label: String,
    active: bool,
    accent: egui::Color32,
) -> egui::Button<'static> {
    if pal.is_oled {
        let fg = if active { accent } else { pal.text };
        let border = if active { accent } else { pal.item_border };
        egui::Button::new(
            egui::RichText::new(label)
                .size(11.5)
                .family(semibold_family())
                .color(fg),
        )
        .fill(egui::Color32::BLACK)
        .stroke(egui::Stroke::new(if active { 1.25 } else { 1.0 }, border))
        .corner_radius(egui::CornerRadius::same(6))
    } else {
        let fill = if active { accent } else { pal.btn_idle };
        egui::Button::new(
            egui::RichText::new(label)
                .size(11.5)
                .family(semibold_family())
                .color(contrast_on(fill)),
        )
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(6))
    }
}

impl ControlCenterApp {
    pub(super) fn render_top_header(
        &mut self,
        ui: &mut egui::Ui,
        pal: UiPalette,
        mut procs: ProcStatus,
        err_count: usize,
        edit_mode: bool,
    ) -> ProcStatus {
        let hdr_w = (ui.available_width() - 2.0).max(320.0);
        let mut tools_btn_rect: Option<egui::Rect> = None;
        let mut tools_just_opened = false;
        let tele = self.current_telemetry();
        let emerald = egui::Color32::from_rgb(16, 185, 129);
        let crimson = egui::Color32::from_rgb(220, 38, 38);

        #[allow(unused_mut)]
        let mut strip1_border: Option<egui::Color32> = None;
        #[cfg(feature = "plus")]
        if self.cfg.secondary_node.role == crate::config::NodeRole::Secondary && !edit_mode {
            let sec_locked = self.is_secondary_rpc_locked();
            strip1_border = Some(if sec_locked {
                egui::Color32::from_rgb(245, 158, 11)
            } else if self.cfg.theme_mode == ThemeMode::Light {
                egui::Color32::from_rgb(13, 148, 136)
            } else {
                egui::Color32::from_rgb(34, 211, 238)
            });
        }

        // =========================================================================
        // STRIP 1: CONTROLS — BRAND, SERVICE SWITCHES, CONSOLES & STOP ALL
        // =========================================================================
        ui.allocate_ui_with_layout(
            egui::vec2(hdr_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(hdr_w);
                ui.set_max_width(hdr_w);
                compact_strip_card(ui, pal, strip1_border, |ui| {
                    let h_in = (hdr_w - 26.0).max(240.0);
                    ui.set_min_width(h_in);
                    ui.set_max_width(h_in);

                    let stop_slot_w = 78.0;
                    let left_controls_w = (h_in - stop_slot_w - 10.0).max(180.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_controls_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(left_controls_w);
                                ui.set_max_width(left_controls_w);
                                ui.horizontal_wrapped(|ui| {
                                    if hamburger_toggle_button(
                                        ui,
                                        pal,
                                        self.nav_expanded,
                                        err_count > 0,
                                    )
                                    .clicked()
                                    {
                                        self.nav_expanded = !self.nav_expanded;
                                    }

                                    let app_name = effective_app_title(&self.cfg, &self.patch);
                                    let ver_str = self.patch.effective_version();
                                    let mut wordmark_clicked = ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new(app_name)
                                                    .size(13.0)
                                                    .family(semibold_family())
                                                    .color(if edit_mode {
                                                        pal.edit_hl
                                                    } else {
                                                        pal.text
                                                    }),
                                            )
                                            .sense(egui::Sense::click())
                                            .selectable(false),
                                        )
                                        .clicked();
                                    let ver_fill = if pal.is_oled {
                                        egui::Color32::BLACK
                                    } else {
                                        pal.well_bg
                                    };
                                    let ver_frame = egui::Frame::NONE
                                        .fill(ver_fill)
                                        .stroke(egui::Stroke::new(1.0, pal.item_border))
                                        .corner_radius(egui::CornerRadius::same(5))
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(ver_str)
                                                        .size(9.5)
                                                        .monospace()
                                                        .color(if edit_mode {
                                                            pal.edit_hl
                                                        } else {
                                                            pal.muted
                                                        }),
                                                )
                                                .sense(egui::Sense::click())
                                                .selectable(false),
                                            )
                                        });
                                    if ver_frame.inner.clicked() {
                                        wordmark_clicked = true;
                                    }
                                    if wordmark_clicked {
                                        self.edit_mode = !self.edit_mode;
                                        self.status_msg = if self.edit_mode {
                                            "Edit Mode UNLOCKED — edit Routing Sets, Families, Sub-Profiles, Engines & paths."
                                                .to_string()
                                        } else {
                                            "Edit Mode LOCKED — back to clean Daily Mode."
                                                .to_string()
                                        };
                                    }

                                    if edit_mode {
                                        ghost_badge(ui, pal, pal.edit_hl, "EDIT MODE");
                                    }

                        #[cfg(feature = "plus")]
                        if self.cfg.secondary_node.role == crate::config::NodeRole::Secondary {
                            let sec_locked = self.is_secondary_rpc_locked();
                            let sec_label = self.cfg.secondary_node.label.trim();
                            let tag = if sec_locked {
                                "SECONDARY • RPC LOCKED".to_string()
                            } else if sec_label.is_empty() {
                                "SECONDARY".to_string()
                            } else {
                                format!("SECONDARY: {}", sec_label.to_uppercase())
                            };
                            let badge_col = if sec_locked {
                                egui::Color32::from_rgb(245, 158, 11)
                            } else if self.cfg.theme_mode == ThemeMode::Light {
                                egui::Color32::from_rgb(13, 148, 136)
                            } else {
                                egui::Color32::from_rgb(34, 211, 238)
                            };
                            ghost_badge(ui, pal, badge_col, &tag);
                            if sec_locked
                                && edit_mode
                                && ui
                                    .small_button("Force Unlock")
                                    .on_hover_text(
                                        "Emergency override: clear Primary's active RPC lease lock immediately.",
                                    )
                                    .clicked()
                            {
                                self.force_unlock_secondary_rpc();
                            }
                        }

                        ui.separator();

                        // SERVICES: ENGINE, FRONTEND (OWU), COMPANION SERVICES (SEARXNG), MCPO
                        let llama_lbl = format!("Engine (:{} )", self.cfg.server_port).replace(" )", ")");
                        if status_dot_pill(
                            ui,
                            pal,
                            &llama_lbl,
                            procs.llama,
                            emerald,
                            "Start or stop the active Routing Set inference engine.",
                        )
                        .clicked()
                        {
                            if procs.llama {
                                stop_tracked_backend();
                                self.loaded_label = None;
                                self.clear_active_rpc_session();
                                procs.llama = false;
                                self.set_procs(procs);
                                self.status_msg =
                                    "Stopped active inference engine — VRAM freed.".to_string();
                            } else if let Some(set) =
                                self.cfg.routing_sets.get(self.cfg.selected_set_idx).cloned()
                            {
                                self.sync_backend_exes();
                                let init_pid =
                                    self.active_session_initial_pid(&set.id).map(str::to_string);
                                match launch_routing_set_detailed(
                                    &self.cfg,
                                    &set,
                                    init_pid.as_deref(),
                                    None,
                                    Arc::clone(&self.llama_console),
                                    Arc::clone(&self.error_logs),
                                    console_notifier(ui.ctx().clone(), llama_vp_id()),
                                ) {
                                    Ok(out) => {
                                        self.loaded_label = Some(format!(
                                            "Routing Set: {} [{}]",
                                            set.name, set.mode
                                        ));
                                        self.record_set_rpc_session(&set, out.rpc_endpoint.as_deref());
                                        procs.llama = true;
                                        self.set_procs(procs);
                                        self.status_msg = if out.used_paired_fallback {
                                            format!(
                                                "Started '{}' on :{} (RPC offline — paired local twins active).",
                                                set.name, self.cfg.server_port
                                            )
                                        } else {
                                            format!(
                                                "Started Routing Set '{}' on :{}.",
                                                set.name, self.cfg.server_port
                                            )
                                        };
                                    }
                                    Err(e) => self.push_error(e),
                                }
                            }
                        }

                        let fe_name = self.cfg.effective_frontend_name().to_string();
                        let owu_lbl = format!("{fe_name} (:{})", self.cfg.owu_port);
                        if status_dot_pill(
                            ui,
                            pal,
                            &owu_lbl,
                            procs.owu,
                            emerald,
                            "Start or stop the configured chat frontend.",
                        )
                        .clicked()
                        {
                            if procs.owu {
                                stop_tracked_frontend();
                                procs.owu = false;
                                self.set_procs(procs);
                                self.status_msg = format!("Stopped {fe_name}.");
                            } else {
                                match launch_open_webui(
                                    &self.cfg,
                                    Arc::clone(&self.owu_console),
                                    Arc::clone(&self.error_logs),
                                    console_notifier(ui.ctx().clone(), owu_vp_id()),
                                ) {
                                    Ok(()) => {
                                        procs.owu = true;
                                        self.set_procs(procs);
                                        self.status_msg = format!(
                                            "Started {fe_name} on port {}.",
                                            self.cfg.owu_port
                                        );
                                    }
                                    Err(e) => self.push_error(e),
                                }
                            }
                        }

                        if cfg!(feature = "plus") {
                            let comp_snap = self.cfg.companion_services.clone();
                            for (ci, svc) in comp_snap.iter().enumerate() {
                                if !svc.enabled || svc.name.trim().is_empty() {
                                    continue;
                                }
                                let is_on = ci < procs.companion_running.len()
                                    && procs.companion_running[ci];
                                let port_tag = if svc.check_port > 0 {
                                    format!(" (:{})", svc.check_port)
                                } else {
                                    String::new()
                                };
                                let lbl = format!("{}{port_tag}", svc.name);
                                if status_dot_pill(
                                    ui,
                                    pal,
                                    &lbl,
                                    is_on,
                                    emerald,
                                    "Toggle companion service",
                                )
                                .clicked()
                                {
                                    let res = if is_on {
                                        stop_companion_service(svc)
                                    } else {
                                        start_companion_service(svc)
                                    };
                                    match res {
                                        Ok(()) => {
                                            if ci < procs.companion_running.len() {
                                                procs.companion_running[ci] = !is_on;
                                            }
                                            self.set_procs(procs);
                                            self.status_msg = format!(
                                                "{} {}...",
                                                if is_on { "Stopping" } else { "Starting" },
                                                svc.name
                                            );
                                        }
                                        Err(e) => self.push_error(e),
                                    }
                                }
                            }
                            if self.cfg.enable_mcpo_toggle {
                                let mcpo_lbl = format!("mcpo (:{})", self.cfg.mcpo_port);
                                if status_dot_pill(
                                    ui,
                                    pal,
                                    &mcpo_lbl,
                                    procs.mcpo,
                                    emerald,
                                    "Toggle mcpo tool proxy",
                                )
                                .clicked()
                                {
                                    if procs.mcpo {
                                        stop_tracked_mcpo();
                                        procs.mcpo = false;
                                        self.set_procs(procs);
                                    } else if let Err(e) = launch_mcpo(&self.cfg) {
                                        self.push_error(e);
                                    } else {
                                        procs.mcpo = true;
                                        self.set_procs(procs);
                                    }
                                }
                            }
                        }

                        // CONSOLES & STOP ALL
                        ui.separator();
                        let llama_win_open = self.show_llama_console.load(Ordering::Relaxed);
                        let owu_win_open = self.show_owu_console.load(Ordering::Relaxed);
                        let any_console_open = llama_win_open || owu_win_open;
                        let fe_con_tag = if fe_name == "Open WebUI" {
                            "OWU"
                        } else {
                            "Frontend"
                        };

                        if status_dot_pill(
                            ui,
                            pal,
                            "Engine Console",
                            llama_win_open,
                            pal.accent,
                            "Show or hide the Engine / llama-swap live console window.",
                        )
                        .clicked()
                        {
                            self.show_llama_console
                                .store(!llama_win_open, Ordering::Relaxed);
                        }

                        let fe_con_lbl = format!("{fe_con_tag} Console");
                        if status_dot_pill(
                            ui,
                            pal,
                            &fe_con_lbl,
                            owu_win_open,
                            emerald,
                            "Show or hide the Frontend live console window.",
                        )
                        .clicked()
                        {
                            self.show_owu_console.store(!owu_win_open, Ordering::Relaxed);
                        }

                        let both_lbl = if any_console_open {
                            "Close Both".to_string()
                        } else {
                            "Open Both".to_string()
                        };
                        if ui
                            .add(strip_button(pal, both_lbl, false, pal.accent))
                            .on_hover_text(
                                "Toggle both Engine Console and Frontend Console windows.",
                            )
                            .clicked()
                        {
                            let next = !any_console_open;
                            self.show_llama_console.store(next, Ordering::Relaxed);
                            self.show_owu_console.store(next, Ordering::Relaxed);
                            if !next {
                                ui.ctx().send_viewport_cmd_to(
                                    llama_vp_id(),
                                    egui::ViewportCommand::Close,
                                );
                                ui.ctx().send_viewport_cmd_to(
                                    owu_vp_id(),
                                    egui::ViewportCommand::Close,
                                );
                            }
                        }

                                });
                            },
                        );

                        // Dedicated right-pinned slot so Stop All NEVER wraps near the top-left [ ≡ ] button
                        ui.allocate_ui_with_layout(
                            egui::vec2(stop_slot_w, 22.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add_sized(
                                        [72.0, 22.0],
                                        strip_button(pal, "Stop All".to_string(), true, crimson),
                                    )
                                    .on_hover_text(
                                        "Stop inference engine, frontend, companion services, and close both console windows.",
                                    )
                                    .clicked()
                                {
                                    self.stop_all_services(
                                        ui.ctx(),
                                        &mut procs,
                                        "All services stopped. Consoles closed & VRAM cleared.",
                                    );
                                }
                            },
                        );
                    });
                });
            },
        );

        ui.add_space(4.0);

        // =========================================================================
        // STRIP 2: TELEMETRY (VRAM / SHARED), SECONDARY NODE / RPC & TOOLS
        // =========================================================================
        ui.allocate_ui_with_layout(
            egui::vec2(hdr_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(hdr_w);
                ui.set_max_width(hdr_w);
                compact_strip_card(ui, pal, None, |ui| {
                    let h_in = (hdr_w - 26.0).max(240.0);
                    ui.set_min_width(h_in);
                    ui.set_max_width(h_in);

                    ui.horizontal_wrapped(|ui| {
                        // LOCAL GPU TELEMETRY METERS
                        if let Some(gpu) = &tele.gpu_vram {
                            let extra_gpus = gpu.extra_active_gpus();
                            let vram_prefix = if extra_gpus.is_empty() { "VRAM" } else { "GPU0" };
                            let vram_val = if gpu.total_mib > 0 {
                                format!("{:.1}/{:.1} GB", gpu.used_gb(), gpu.total_gb())
                            } else {
                                format!("{:.1} GB", gpu.used_gb())
                            };
                            let mut tip = if gpu.devices.len() > 1 {
                                let mut lines = Vec::new();
                                for d in &gpu.devices {
                                    let status_tag = if d.index > 0 && !d.is_actively_used() {
                                        " (idle)"
                                    } else {
                                        ""
                                    };
                                    lines.push(format!(
                                        "GPU{} ({}) — {} / {} MiB{status_tag}",
                                        d.index, d.name, d.used_mib, d.total_mib
                                    ));
                                }
                                lines.push(format!(
                                    "Pooled Local VRAM: {:.1} / {:.1} GB",
                                    gpu.pooled_used_mib() as f64 / 1024.0,
                                    gpu.pooled_total_mib() as f64 / 1024.0
                                ));
                                lines.join("\n")
                            } else if gpu.total_mib > 0 {
                                format!(
                                    "{} — Dedicated: {} / {} MiB",
                                    gpu.name, gpu.used_mib, gpu.total_mib
                                )
                            } else {
                                format!("{} — Dedicated: {} MiB", gpu.name, gpu.used_mib)
                            };
                            if let Some(su) = gpu.shared_used_mib {
                                if let Some(st) = gpu.shared_total_mib.filter(|&v| v > 0) {
                                    tip.push_str(&format!("\nShared GPU: {su} / {st} MiB"));
                                } else {
                                    tip.push_str(&format!("\nShared GPU: {su} MiB"));
                                }
                            }
                            if let (Some(ru), Some(rt)) =
                                (gpu.sys_ram_used_gb(), gpu.sys_ram_total_gb())
                            {
                                tip.push_str(&format!("\nSystem RAM: {ru:.1} / {rt:.1} GB"));
                            }

                            let vram_hist = if self.cfg.show_vram_sparkline {
                                Some(self.vram_history.as_slice())
                            } else {
                                None
                            };
                            telemetry_meter(
                                ui,
                                pal,
                                vram_prefix,
                                &vram_val,
                                gpu.usage_ratio() as f32,
                                138.0,
                                vram_hist,
                                &tip,
                            );

                            if let Some(sh_used_mib) = gpu.shared_used_mib {
                                let sh_used_gb = gpu.shared_used_gb().unwrap_or(0.0);
                                let sh_val = if let Some(sh_tot_gb) =
                                    gpu.shared_total_gb().filter(|&g| g > 0.0)
                                {
                                    format!("{sh_used_gb:.1}/{sh_tot_gb:.1} GB")
                                } else {
                                    format!("{sh_used_gb:.1} GB")
                                };
                                let sh_ratio = if let Some(st) =
                                    gpu.shared_total_mib.filter(|&v| v > 0)
                                {
                                    (sh_used_mib as f32 / st as f32).clamp(0.0, 1.0)
                                } else {
                                    (sh_used_mib as f32 / 4096.0).clamp(0.0, 1.0)
                                };
                                let sh_hist = if self.cfg.show_vram_sparkline {
                                    Some(self.shared_history.as_slice())
                                } else {
                                    None
                                };
                                telemetry_meter(
                                    ui, pal, "Shared", &sh_val, sh_ratio, 134.0, sh_hist, &tip,
                                );
                            }

                            for d in extra_gpus {
                                let d_lbl = format!("GPU{}", d.index);
                                let d_val = if d.total_mib > 0 {
                                    format!("{:.1}/{:.1} GB", d.used_gb(), d.total_gb())
                                } else {
                                    format!("{:.1} GB", d.used_gb())
                                };
                                telemetry_meter(
                                    ui,
                                    pal,
                                    &d_lbl,
                                    &d_val,
                                    d.usage_ratio() as f32,
                                    122.0,
                                    None,
                                    &tip,
                                );
                            }
                        } else {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new("GPU Telemetry: Idle")
                                        .size(11.5)
                                        .color(pal.muted),
                                )
                                .selectable(false),
                            );
                        }

                        #[cfg(feature = "plus")]
                        self.render_primary_remote_telemetry(ui, pal);

                        if procs.llama && tele.swap_reachable {
                            ui.separator();
                            if tele.running_models.is_empty() {
                                ghost_badge(ui, pal, pal.muted, "Swap: Idle");
                            } else {
                                let names: Vec<&str> = tele
                                    .running_models
                                    .iter()
                                    .map(|m| m.model.as_str())
                                    .collect();
                                let active_lbl = format!("Active: {}  [Soft Unload]", names.join(", "));
                                if ui
                                    .add(strip_button(pal, active_lbl, true, pal.accent))
                                    .on_hover_text(
                                        "Live model loaded by llama-swap. Click to Soft Unload VRAM without stopping the router.",
                                    )
                                    .clicked()
                                {
                                    self.trigger_soft_unload("");
                                }
                            }
                        }

                        // SECONDARY NODE / LIVE RPC STATUS
                        #[cfg(feature = "plus")]
                        let handled_primary_lan = self.render_primary_lan_zone4(ui, pal, &mut procs);
                        #[cfg(not(feature = "plus"))]
                        let handled_primary_lan = false;

                        if !handled_primary_lan {
                            if let Some(rpc_ep) = self.cfg.secondary_node.rpc_endpoint() {
                                ui.separator();
                                let checking = self.rpc_checking.load(Ordering::Relaxed);
                                let sec_label = self.cfg.secondary_node.label.trim();
                                let prefix = if sec_label.is_empty()
                                    || sec_label.eq_ignore_ascii_case("Secondary Node")
                                {
                                    "RPC".to_string()
                                } else {
                                    format!("{sec_label} RPC")
                                };
                                let rpc_active = self.has_active_rpc_session();
                                let rpc_online = tele.rpc_endpoint.as_deref() == Some(rpc_ep.as_str())
                                    && tele.rpc_online == Some(true);
                                let (rpc_lbl, dot_col, is_on) = if rpc_active {
                                    (format!("{prefix}: Active"), emerald, true)
                                } else if checking {
                                    (
                                        format!("{prefix}: Checking..."),
                                        egui::Color32::from_rgb(245, 158, 11),
                                        true,
                                    )
                                } else if rpc_online {
                                    (format!("{prefix}: Online"), emerald, true)
                                } else {
                                    (format!("{prefix}: Offline"), pal.muted, false)
                                };
                                let rpc_tip = if rpc_active {
                                    format!(
                                        "Secondary RPC endpoint: {rpc_ep} (active in running session)\nFallback policy: {}\nProbing is paused while active so ggml-rpc-server is never interrupted.",
                                        self.cfg.secondary_node.rpc_fallback.label()
                                    )
                                } else {
                                    format!(
                                        "Secondary RPC endpoint: {rpc_ep}\nFallback policy: {}\nProbed on startup, pre-launch, or on click (no periodic polling to keep ggml-rpc-server clean).",
                                        self.cfg.secondary_node.rpc_fallback.label()
                                    )
                                };
                                if status_dot_pill(ui, pal, &rpc_lbl, is_on, dot_col, &rpc_tip)
                                    .clicked()
                                {
                                    if rpc_active {
                                        self.status_msg = format!(
                                            "RPC session is active on {rpc_ep} - skipping manual probe so ggml-rpc-server is not interrupted."
                                        );
                                    } else {
                                        self.trigger_rpc_probe(ui.ctx());
                                    }
                                }
                            } else if !self.cfg.secondary_node.host.trim().is_empty() {
                                ui.separator();
                                ghost_badge(ui, pal, pal.muted, "RPC: Disabled");
                            }
                        }

                        // TOOLS POPOVER BUTTON (RIGHT-ALIGNED, FILLED ACCENT DOWNWARD ARROW)
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let tools_resp = tools_dropdown_button(ui, pal, self.show_tools_menu);
                            tools_btn_rect = Some(tools_resp.rect);
                            if tools_resp.clicked() {
                                self.show_tools_menu = !self.show_tools_menu;
                                if self.show_tools_menu {
                                    tools_just_opened = true;
                                }
                            }
                        });
                    });
                });
            },
        );

        // TOOLS POPOVER OVERLAY
        if self.show_tools_menu
            && let Some(anchor) = tools_btn_rect
        {
            let pos = egui::pos2((anchor.right() - 205.0).max(8.0), anchor.bottom() + 4.0);
            let mut close_menu = false;
            let area_resp = egui::Area::new(
                egui::Id::from(egui::ViewportId::ROOT).with("cc_header_tools_popover"),
            )
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(1.0, pal.card_border))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        let item_sz = egui::vec2(188.0, 26.0);
                        ui.set_min_width(item_sz.x);

                        if ui
                            .add_sized(item_sz, egui::Button::new("Open Browser"))
                            .clicked()
                        {
                            platform::open_url(&self.cfg.effective_frontend_url());
                            close_menu = true;
                        }

                        let swap_on = procs.llama && tele.swap_reachable;
                        if ui
                            .add_enabled_ui(swap_on, |ui| {
                                ui.add_sized(item_sz, egui::Button::new("Swap /ui"))
                                    .on_disabled_hover_text(
                                        "Start a llama-swap Routing Set to open Swap /ui.",
                                    )
                            })
                            .inner
                            .clicked()
                        {
                            platform::open_url(&crate::runtime::llama_swap_ui_url(
                                &self.cfg.server_host,
                                self.cfg.server_port,
                            ));
                            close_menu = true;
                        }

                        let can_soft_unload = swap_on && !tele.running_models.is_empty();
                        if ui
                            .add_enabled_ui(can_soft_unload, |ui| {
                                ui.add_sized(item_sz, egui::Button::new("Soft Unload VRAM"))
                                    .on_disabled_hover_text(
                                        "Available when llama-swap has an active model loaded in VRAM.",
                                    )
                            })
                            .inner
                            .clicked()
                        {
                            self.trigger_soft_unload("");
                            close_menu = true;
                        }

                        if cfg!(feature = "plus") {
                            let has_owu = !self.cfg.update_owu_bat.trim().is_empty();
                            let has_py = !self.cfg.update_python_bat.trim().is_empty();
                            let scripts: Vec<_> = self
                                .cfg
                                .quick_scripts
                                .iter()
                                .filter(|s| {
                                    !s.label.trim().is_empty() && !s.path.trim().is_empty()
                                })
                                .cloned()
                                .collect();
                            if has_owu || has_py || !scripts.is_empty() {
                                ui.separator();
                                if has_owu
                                    && ui
                                        .add_sized(item_sz, egui::Button::new("Update OWU"))
                                        .clicked()
                                {
                                    if let Err(e) = run_bat_file(&self.cfg.update_owu_bat) {
                                        self.push_error(e);
                                    } else {
                                        self.status_msg =
                                            "Launched Update OWU script.".to_string();
                                    }
                                    close_menu = true;
                                }
                                if has_py
                                    && ui
                                        .add_sized(item_sz, egui::Button::new("Update Python"))
                                        .clicked()
                                {
                                    if let Err(e) = run_bat_file(&self.cfg.update_python_bat) {
                                        self.push_error(e);
                                    } else {
                                        self.status_msg =
                                            "Launched Update Python script.".to_string();
                                    }
                                    close_menu = true;
                                }
                                for sc in scripts {
                                    if ui
                                        .add_sized(item_sz, egui::Button::new(&sc.label))
                                        .clicked()
                                    {
                                        if let Err(e) = run_bat_file(&sc.path) {
                                            self.push_error(e);
                                        } else {
                                            self.status_msg = format!("Launched {}.", sc.label);
                                        }
                                        close_menu = true;
                                    }
                                }
                            }
                        }
                    });
            });

            let esc = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
            if close_menu || esc || (!tools_just_opened && area_resp.response.clicked_elsewhere()) {
                self.show_tools_menu = false;
            }
        }

        procs
    }
}#[cfg(feature = "plus")]
impl ControlCenterApp {
    fn render_primary_remote_telemetry(&self, ui: &mut egui::Ui, pal: UiPalette) {
        if self.cfg.secondary_node.role != crate::config::NodeRole::Primary {
            return;
        }
        let Some(rem) = self.current_remote_status() else {
            return;
        };
        if rem.vram_total_mib == 0 && rem.vram_used_mib == 0 {
            return;
        }
        let is_light = self.cfg.theme_mode == ThemeMode::Light;
        let lbl_prefix = {
            let l = self.cfg.secondary_node.label.trim();
            if l.is_empty() || l.eq_ignore_ascii_case("Secondary Node") {
                "Sec"
            } else {
                l
            }
        };
        let ratio = if rem.vram_total_mib == 0 {
            0.0
        } else {
            (rem.vram_used_mib as f64 / rem.vram_total_mib as f64).clamp(0.0, 1.0)
        };
        let vcol = if rem.vram_total_mib > 0 && ratio >= 0.90 {
            egui::Color32::from_rgb(239, 68, 68)
        } else if rem.vram_total_mib > 0 && ratio >= 0.75 {
            egui::Color32::from_rgb(245, 158, 11)
        } else if is_light {
            egui::Color32::from_rgb(13, 148, 136)
        } else {
            egui::Color32::from_rgb(34, 211, 238)
        };
        let vram_txt = if rem.vram_total_mib > 0 {
            format!(
                "{lbl_prefix} VRAM: {:.1}/{:.1} GB",
                rem.vram_used_mib as f64 / 1024.0,
                rem.vram_total_mib as f64 / 1024.0
            )
        } else {
            format!("{lbl_prefix} VRAM: {:.1} GB", rem.vram_used_mib as f64 / 1024.0)
        };
        let mut tip = format!(
            "{lbl_prefix} ({}) — Mode: {}\nDedicated: {} / {} MiB",
            rem.gpu_name,
            rem.mode.label(),
            rem.vram_used_mib,
            rem.vram_total_mib
        );
        if let Some(su) = rem.shared_used_mib {
            if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                tip.push_str(&format!("\nShared GPU: {su} / {st} MiB"));
            } else {
                tip.push_str(&format!("\nShared GPU: {su} MiB"));
            }
        }
        if !rem.loaded_model_alias.is_empty() {
            tip.push_str(&format!("\nPeer Loaded: {}", rem.loaded_model_alias));
        }

        ui.separator();
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(egui::RichText::new(vram_txt).size(10.8).strong().color(vcol))
                .on_hover_text(&tip);
            if let Some(su) = rem.shared_used_mib {
                let sh_col = if su >= 1536 {
                    egui::Color32::from_rgb(239, 68, 68)
                } else if su >= 512 {
                    egui::Color32::from_rgb(245, 158, 11)
                } else {
                    pal.muted
                };
                let sh_txt = if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                    format!(
                        "Shared: {:.1}/{:.1} GB",
                        su as f64 / 1024.0,
                        st as f64 / 1024.0
                    )
                } else {
                    format!("Shared: {:.1} GB", su as f64 / 1024.0)
                };
                ui.label(egui::RichText::new(sh_txt).size(10.3).strong().color(sh_col))
                    .on_hover_text(&tip);
            }
        });
    }

    fn render_primary_lan_zone4(
        &mut self,
        ui: &mut egui::Ui,
        pal: UiPalette,
        procs: &mut ProcStatus,
    ) -> bool {
        if self.cfg.secondary_node.role != crate::config::NodeRole::Primary {
            return false;
        }
        if self.cfg.secondary_node.host.trim().is_empty() {
            return false;
        }

        ui.separator();
        let sec_name = {
            let l = self.cfg.secondary_node.label.trim();
            if l.is_empty() { "Secondary" } else { l }
        };
        let busy = self.lan_cmd_busy.load(Ordering::Relaxed);
        let remote = self.current_remote_status();

        if let Some(rem) = remote {
            let locked = rem.rpc_locked || self.has_active_rpc_session();
            let lock_tip = "Unload active RPC model first";

            ui.label(egui::RichText::new(format!("{sec_name}:")).size(11.0).strong().color(pal.muted));

            let sb_active = rem.mode == crate::config::SecondaryMode::Standby;
            let sb_fill = if sb_active { pal.accent } else { pal.btn_idle };
            let sb_btn = ui
                .add_enabled(
                    !locked && !busy,
                    egui::Button::new(
                        egui::RichText::new("Standby")
                            .size(11.0)
                            .strong()
                            .color(contrast_on(sb_fill)),
                    )
                    .fill(sb_fill),
                )
                .on_disabled_hover_text(lock_tip);
            if sb_btn.clicked() && !sb_active {
                self.send_primary_mode_cmd(ui.ctx(), "/mode/standby", None, "Standby");
            }

            let peer_active = rem.mode == crate::config::SecondaryMode::Peer;
            let peer_fill = if peer_active {
                egui::Color32::from_rgb(14, 116, 144)
            } else {
                pal.btn_idle
            };
            let peer_lbl = if peer_active && !rem.loaded_model_alias.is_empty() {
                format!("Peer: {}", rem.loaded_model_alias)
            } else {
                "Peer".to_string()
            };
            let peer_btn = ui
                .add_enabled(
                    !locked && !busy,
                    egui::Button::new(
                        egui::RichText::new(peer_lbl)
                            .size(11.0)
                            .strong()
                            .color(contrast_on(peer_fill)),
                    )
                    .fill(peer_fill),
                )
                .on_disabled_hover_text(lock_tip);
            if peer_btn.clicked() && !peer_active {
                self.send_primary_mode_cmd(ui.ctx(), "/mode/peer", None, "Peer");
            }

            if peer_active && !rem.available_aliases.is_empty() {
                let mut picked: Option<String> = None;
                egui::ComboBox::from_id_salt("cc_primary_peer_model_pick")
                    .width(95.0)
                    .selected_text(if rem.loaded_model_alias.is_empty() {
                        "Load..."
                    } else {
                        "Swap..."
                    })
                    .show_ui(ui, |ui| {
                        for alias in &rem.available_aliases {
                            if ui
                                .selectable_label(alias == &rem.loaded_model_alias, alias)
                                .clicked()
                            {
                                picked = Some(alias.clone());
                            }
                        }
                    });
                if let Some(alias) = picked {
                    self.trigger_primary_peer_model_load(ui.ctx(), &alias);
                }
            }

            let rpc_active = rem.mode == crate::config::SecondaryMode::Rpc;
            let rpc_fill = if rpc_active {
                egui::Color32::from_rgb(16, 125, 78)
            } else {
                pal.btn_idle
            };
            let rpc_lbl = if locked && rpc_active {
                "RPC [Locked]"
            } else {
                "RPC"
            };
            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(
                        egui::RichText::new(rpc_lbl)
                            .size(11.0)
                            .strong()
                            .color(contrast_on(rpc_fill)),
                    )
                    .fill(rpc_fill),
                )
                .clicked()
                && !rpc_active
            {
                self.send_primary_mode_cmd(ui.ctx(), "/mode/rpc", None, "RPC");
            }

            if self.lan_reload_pending && procs.llama {
                let rel_fill = egui::Color32::from_rgb(217, 119, 6);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Reload Now")
                                .size(11.0)
                                .strong()
                                .color(contrast_on(rel_fill)),
                        )
                        .fill(rel_fill),
                    )
                    .on_hover_text("Reload Primary router immediately with the new Secondary node mode.")
                    .clicked()
                {
                    self.reload_primary_after_secondary_change(ui.ctx(), procs);
                }
            }
        } else {
            let off_lbl = if busy {
                format!("{sec_name}: Checking...")
            } else {
                format!("{sec_name}: Offline")
            };
            let off_fill = if busy {
                egui::Color32::from_rgb(180, 120, 16)
            } else {
                pal.btn_idle
            };
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(off_lbl)
                            .size(11.0)
                            .strong()
                            .color(contrast_on(off_fill)),
                    )
                    .fill(off_fill)
                    .corner_radius(egui::CornerRadius::same(14)),
                )
                .on_hover_text("Click to re-check Secondary LAN Control Port (GET /status).")
                .clicked()
            {
                self.trigger_primary_status_refresh(ui.ctx());
            }
        }
        true
    }
}