use super::console::{console_notifier, llama_vp_id, owu_vp_id};
use super::drawer::RightDrawerTab;
use super::theme::{contrast_on, themed_card, UiPalette};
use super::{effective_app_title, ControlCenterApp};
use crate::config::ThemeMode;
use crate::platform;
use crate::runtime::{
    launch_mcpo, launch_open_webui, launch_routing_set_detailed, run_bat_file, start_companion_service,
    stop_companion_service, stop_tracked_backend, stop_tracked_frontend, stop_tracked_mcpo,
    ProcStatus,
};
use eframe::egui;
use std::sync::atomic::Ordering;
use std::sync::Arc;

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

        ui.allocate_ui_with_layout(
            egui::vec2(hdr_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(hdr_w);
                ui.set_max_width(hdr_w);
                #[allow(unused_mut)]
                let mut hdr_frame = themed_card(pal);
                #[cfg(feature = "plus")]
                if self.cfg.secondary_node.role == crate::config::NodeRole::Secondary && !edit_mode {
                    let sec_locked = self.is_secondary_rpc_locked();
                    let sec_border = if sec_locked {
                        egui::Color32::from_rgb(245, 158, 11)
                    } else if self.cfg.theme_mode == ThemeMode::Light {
                        egui::Color32::from_rgb(13, 148, 136)
                    } else {
                        egui::Color32::from_rgb(34, 211, 238)
                    };
                    hdr_frame = hdr_frame.stroke(egui::Stroke::new(1.5, sec_border));
                }
                hdr_frame.show(ui, |ui| {
                    let h_in = (hdr_w - 28.0).max(240.0);
                    ui.set_min_width(h_in);
                    ui.set_max_width(h_in);

                    // ROW 1: TITLE & WORKSPACE TOGGLES
                    ui.horizontal_wrapped(|ui| {
                        let title_str = if edit_mode {
                            format!(
                                "{} {}  [EDIT MODE]",
                                effective_app_title(&self.cfg, &self.patch).to_uppercase(),
                                self.patch.effective_version()
                            )
                        } else {
                            format!(
                                "{} {}",
                                effective_app_title(&self.cfg, &self.patch).to_uppercase(),
                                self.patch.effective_version()
                            )
                        };
                        let title_col = if edit_mode { pal.edit_hl } else { pal.text };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title_str)
                                    .size(17.5)
                                    .strong()
                                    .color(title_col),
                            )
                            .selectable(false),
                        );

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
                            let badge_fill = if sec_locked {
                                egui::Color32::from_rgb(217, 119, 6)
                            } else if self.cfg.theme_mode == ThemeMode::Light {
                                egui::Color32::from_rgb(13, 148, 136)
                            } else {
                                egui::Color32::from_rgb(14, 116, 144)
                            };
                            egui::Frame::NONE
                                .fill(badge_fill)
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(tag)
                                            .size(10.5)
                                            .strong()
                                            .color(contrast_on(badge_fill)),
                                    );
                                });
                            if sec_locked
                                && edit_mode
                                && ui
                                    .small_button("Force Unlock")
                                    .on_hover_text("Emergency override: clear Primary's active RPC lease lock immediately.")
                                    .clicked()
                            {
                                self.force_unlock_secondary_rpc();
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let err_lbl = format!("Error Log ({err_count})");
                            let err_fill = if err_count > 0 {
                                egui::Color32::from_rgb(165, 32, 38)
                            } else {
                                pal.btn_idle
                            };
                            let err_txt = contrast_on(err_fill);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(err_lbl).strong().color(err_txt),
                                    )
                                    .fill(err_fill),
                                )
                                .clicked()
                            {
                                self.show_error_log = !self.show_error_log;
                            }

                            let code_open = self.right_drawer == Some(RightDrawerTab::CodeYaml);
                            let code_fill = if code_open { pal.accent } else { pal.btn_idle };
                            let code_btn = egui::Button::new(
                                egui::RichText::new("Code / YAML")
                                    .strong()
                                    .color(contrast_on(code_fill)),
                            )
                            .fill(code_fill);
                            if ui.add(code_btn).clicked() {
                                self.right_drawer = if code_open {
                                    None
                                } else {
                                    Some(RightDrawerTab::CodeYaml)
                                };
                            }

                            if cfg!(feature = "plus") {
                                let help_open = self.right_drawer == Some(RightDrawerTab::Help);
                                let help_fill = if help_open { pal.accent } else { pal.btn_idle };
                                let help_btn = egui::Button::new(
                                    egui::RichText::new("Help")
                                        .strong()
                                        .color(contrast_on(help_fill)),
                                )
                                .fill(help_fill);
                                if ui.add(help_btn).clicked() {
                                    self.right_drawer = if help_open {
                                        None
                                    } else {
                                        Some(RightDrawerTab::Help)
                                    };
                                }
                            }

                            let th_fill = if self.show_theme_bar {
                                pal.accent
                            } else {
                                pal.btn_idle
                            };
                            let th_btn = egui::Button::new(
                                egui::RichText::new("Theme")
                                    .strong()
                                    .color(contrast_on(th_fill)),
                            )
                            .fill(th_fill);
                            if ui.add(th_btn).clicked() {
                                self.show_theme_bar = !self.show_theme_bar;
                            }

                            let hint_lbl = if self.show_plain_hints {
                                "Hints: ON"
                            } else {
                                "Hints: OFF"
                            };
                            let hint_fill = if self.show_plain_hints {
                                egui::Color32::from_rgb(16, 125, 78)
                            } else {
                                pal.btn_idle
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(hint_lbl)
                                            .strong()
                                            .color(contrast_on(hint_fill)),
                                    )
                                    .fill(hint_fill),
                                )
                                .clicked()
                            {
                                self.show_plain_hints = !self.show_plain_hints;
                            }

                            let (em_lbl, em_fill) = if edit_mode {
                                ("EDIT MODE: ON", pal.edit_hl)
                            } else {
                                ("Edit Mode: OFF", pal.btn_idle)
                            };
                            let em_btn = egui::Button::new(
                                egui::RichText::new(em_lbl)
                                    .strong()
                                    .color(contrast_on(em_fill)),
                            )
                            .fill(em_fill)
                            .corner_radius(egui::CornerRadius::same(14));
                            if ui.add(em_btn).clicked() {
                                self.edit_mode = !self.edit_mode;
                                self.status_msg = if self.edit_mode {
                                    "Edit Mode UNLOCKED — edit Routing Sets, Families, Sub-Profiles, Engines, and paths.".to_string()
                                } else {
                                    "Edit Mode LOCKED — back to clean Daily Mode.".to_string()
                                };
                            }
                        });
                    });

                    // COLLAPSIBLE THEME BAR
                    if self.show_theme_bar {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Surface:").size(12.0).color(pal.muted));
                            let mut theme_changed = false;
                            theme_changed |= ui
                                .selectable_value(
                                    &mut self.cfg.theme_mode,
                                    ThemeMode::OledBlack,
                                    "OLED Black (#000)",
                                )
                                .changed();
                            theme_changed |= ui
                                .selectable_value(
                                    &mut self.cfg.theme_mode,
                                    ThemeMode::Grey,
                                    "Grey (Mid)",
                                )
                                .changed();
                            theme_changed |= ui
                                .selectable_value(
                                    &mut self.cfg.theme_mode,
                                    ThemeMode::Light,
                                    "Warm Matte Light",
                                )
                                .changed();

                            ui.separator();
                            ui.label(egui::RichText::new("Accent:").size(12.0).color(pal.muted));
                            let presets: &[(&str, [u8; 3])] = &[
                                ("Blue", [59, 130, 246]),
                                ("Emerald", [16, 185, 129]),
                                ("Cyan", [6, 182, 212]),
                                ("Yellow", [250, 204, 21]),
                                ("Amber", [245, 158, 11]),
                                ("Rose", [244, 63, 94]),
                                ("Violet", [139, 92, 246]),
                            ];
                            for (name, rgb) in presets {
                                let c = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let selected = self.cfg.accent_rgb == *rgb;
                                let sw = egui::Button::new("")
                                    .fill(c)
                                    .min_size(egui::vec2(20.0, 20.0))
                                    .stroke(if selected {
                                        egui::Stroke::new(2.0, pal.text)
                                    } else {
                                        egui::Stroke::new(1.0, pal.card_border)
                                    });
                                if ui.add(sw).on_hover_text(*name).clicked() {
                                    self.cfg.accent_rgb = *rgb;
                                    theme_changed = true;
                                }
                            }

                            let mut custom = egui::Color32::from_rgb(
                                self.cfg.accent_rgb[0],
                                self.cfg.accent_rgb[1],
                                self.cfg.accent_rgb[2],
                            );
                            if ui.color_edit_button_srgba(&mut custom).changed() {
                                self.cfg.accent_rgb = [custom.r(), custom.g(), custom.b()];
                                theme_changed = true;
                            }

                            if theme_changed {
                                self.save_now("Saved theme & accent preference.");
                            }
                        });
                    }

                    ui.add_space(6.0);

                    // ROW 2: 5-ZONE OPERATIONAL BAR
                    // [1. Services] | [2. Consoles + Stop All] | [3. Stacked Telemetry] | [4. Live RPC] | [5. Tools]
                    ui.horizontal_wrapped(|ui| {
                        // ZONE 1: SERVICES
                        let llama_lbl = if procs.llama {
                            format!("Engine (:{}): ON", self.cfg.server_port)
                        } else {
                            format!("Engine (:{}): OFF", self.cfg.server_port)
                        };
                        let llama_fill = if procs.llama {
                            egui::Color32::from_rgb(16, 125, 78)
                        } else {
                            pal.btn_idle
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(llama_lbl)
                                        .strong()
                                        .color(contrast_on(llama_fill)),
                                )
                                .fill(llama_fill)
                                .corner_radius(egui::CornerRadius::same(14)),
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
                        let owu_lbl = if procs.owu {
                            format!("{fe_name} (:{}): ON", self.cfg.owu_port)
                        } else {
                            format!("{fe_name} (:{}): OFF", self.cfg.owu_port)
                        };
                        let owu_fill = if procs.owu {
                            egui::Color32::from_rgb(16, 125, 78)
                        } else {
                            pal.btn_idle
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(owu_lbl)
                                        .strong()
                                        .color(contrast_on(owu_fill)),
                                )
                                .fill(owu_fill)
                                .corner_radius(egui::CornerRadius::same(14)),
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
                                let lbl = if is_on {
                                    format!("{}{port_tag}: ON", svc.name)
                                } else {
                                    format!("{}{port_tag}: OFF", svc.name)
                                };
                                let fill = if is_on {
                                    egui::Color32::from_rgb(16, 125, 78)
                                } else {
                                    pal.btn_idle
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(lbl)
                                                .strong()
                                                .color(contrast_on(fill)),
                                        )
                                        .fill(fill)
                                        .corner_radius(egui::CornerRadius::same(14)),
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
                                let mcpo_lbl = if procs.mcpo {
                                    format!("mcpo (:{}): ON", self.cfg.mcpo_port)
                                } else {
                                    format!("mcpo (:{}): OFF", self.cfg.mcpo_port)
                                };
                                let mcpo_fill = if procs.mcpo {
                                    egui::Color32::from_rgb(16, 125, 78)
                                } else {
                                    pal.btn_idle
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(mcpo_lbl)
                                                .strong()
                                                .color(contrast_on(mcpo_fill)),
                                        )
                                        .fill(mcpo_fill)
                                        .corner_radius(egui::CornerRadius::same(14)),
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

                        // ZONE 2: CONSOLES & STOP ALL
                        ui.separator();
                        let llama_win_open = self.show_llama_console.load(Ordering::Relaxed);
                        let owu_win_open = self.show_owu_console.load(Ordering::Relaxed);
                        let any_console_open = llama_win_open || owu_win_open;
                        let fe_con_tag = if fe_name == "Open WebUI" {
                            "OWU"
                        } else {
                            "Frontend"
                        };

                        let l_fill = if llama_win_open {
                            pal.accent
                        } else {
                            pal.btn_idle
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(if llama_win_open {
                                        "Engine Console [ON]"
                                    } else {
                                        "Engine Console"
                                    })
                                    .strong()
                                    .color(contrast_on(l_fill)),
                                )
                                .fill(l_fill),
                            )
                            .clicked()
                        {
                            self.show_llama_console
                                .store(!llama_win_open, Ordering::Relaxed);
                        }

                        let o_fill = if owu_win_open {
                            egui::Color32::from_rgb(16, 125, 78)
                        } else {
                            pal.btn_idle
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(if owu_win_open {
                                        format!("{fe_con_tag} Console [ON]")
                                    } else {
                                        format!("{fe_con_tag} Console")
                                    })
                                    .strong()
                                    .color(contrast_on(o_fill)),
                                )
                                .fill(o_fill),
                            )
                            .clicked()
                        {
                            self.show_owu_console.store(!owu_win_open, Ordering::Relaxed);
                        }

                        if ui
                            .button(if any_console_open {
                                "Close Both"
                            } else {
                                "Open Both"
                            })
                            .on_hover_text("Toggle both Engine Console and Frontend Console windows.")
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

                        let stop_fill = egui::Color32::from_rgb(145, 32, 38);
                        let stop_all = egui::Button::new(
                            egui::RichText::new("Stop All")
                                .strong()
                                .color(contrast_on(stop_fill)),
                        )
                        .fill(stop_fill);
                        if ui
                            .add(stop_all)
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

                        // ZONE 3: STACKED LOCAL TELEMETRY + ACTIVE SWAP MODEL
                        if tele.gpu_vram.is_some() || (procs.llama && tele.swap_reachable) {
                            ui.separator();
                        }
                        if let Some(gpu) = &tele.gpu_vram {
                            let is_light = self.cfg.theme_mode == ThemeMode::Light;
                            let ratio = gpu.usage_ratio();
                            let vram_col = if gpu.total_mib > 0 && ratio >= 0.90 {
                                egui::Color32::from_rgb(239, 68, 68)
                            } else if gpu.total_mib > 0 && ratio >= 0.75 {
                                egui::Color32::from_rgb(245, 158, 11)
                            } else if is_light {
                                egui::Color32::from_rgb(14, 124, 78)
                            } else {
                                egui::Color32::from_rgb(52, 211, 153)
                            };
                            let extra_gpus = gpu.extra_active_gpus();
                            let vram_prefix = if extra_gpus.is_empty() { "VRAM" } else { "GPU0" };
                            let vram_lbl = if gpu.total_mib > 0 {
                                format!("{vram_prefix}: {:.1}/{:.1} GB", gpu.used_gb(), gpu.total_gb())
                            } else {
                                format!("{vram_prefix}: {:.1} GB", gpu.used_gb())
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

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new(vram_lbl)
                                        .size(11.0)
                                        .strong()
                                        .color(vram_col),
                                )
                                .on_hover_text(&tip);

                                if let Some(sh_used_mib) = gpu.shared_used_mib {
                                    let sh_col = if sh_used_mib >= 1536 {
                                        egui::Color32::from_rgb(239, 68, 68)
                                    } else if sh_used_mib >= 512 {
                                        egui::Color32::from_rgb(245, 158, 11)
                                    } else {
                                        pal.muted
                                    };
                                    let sh_used_gb = gpu.shared_used_gb().unwrap_or(0.0);
                                    let sh_lbl = if let Some(sh_tot_gb) =
                                        gpu.shared_total_gb().filter(|&g| g > 0.0)
                                    {
                                        format!("Shared: {sh_used_gb:.1}/{sh_tot_gb:.1} GB")
                                    } else {
                                        format!("Shared: {sh_used_gb:.1} GB")
                                    };
                                    ui.label(
                                        egui::RichText::new(sh_lbl)
                                            .size(10.5)
                                            .strong()
                                            .color(sh_col),
                                    )
                                    .on_hover_text(&tip);
                                }
                            });

                            if !extra_gpus.is_empty() {
                                for pair in extra_gpus.chunks(2) {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        for d in pair {
                                            let r = d.usage_ratio();
                                            let d_col = if d.total_mib > 0 && r >= 0.90 {
                                                egui::Color32::from_rgb(239, 68, 68)
                                            } else if d.total_mib > 0 && r >= 0.75 {
                                                egui::Color32::from_rgb(245, 158, 11)
                                            } else if is_light {
                                                egui::Color32::from_rgb(14, 124, 78)
                                            } else {
                                                egui::Color32::from_rgb(52, 211, 153)
                                            };
                                            let d_lbl = if d.total_mib > 0 {
                                                format!("GPU{}: {:.1}/{:.1} GB", d.index, d.used_gb(), d.total_gb())
                                            } else {
                                                format!("GPU{}: {:.1} GB", d.index, d.used_gb())
                                            };
                                            ui.label(
                                                egui::RichText::new(d_lbl)
                                                    .size(10.8)
                                                    .strong()
                                                    .color(d_col),
                                            )
                                            .on_hover_text(&tip);
                                        }
                                    });
                                }
                            }
                        }

                        #[cfg(feature = "plus")]
                        self.render_primary_remote_telemetry(ui, pal);

                        if procs.llama && tele.swap_reachable {
                            if tele.running_models.is_empty() {
                                ui.label(
                                    egui::RichText::new("Swap: Idle")
                                        .size(11.0)
                                        .color(pal.muted),
                                )
                                .on_hover_text(
                                    "llama-swap is running with no model currently loaded in VRAM.",
                                );
                            } else {
                                let names: Vec<&str> = tele
                                    .running_models
                                    .iter()
                                    .map(|m| m.model.as_str())
                                    .collect();
                                let active_lbl = format!("Active: {}  [Unload]", names.join(", "));
                                let act_fill = pal.item_bg;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(active_lbl)
                                                .size(11.0)
                                                .strong()
                                                .color(pal.accent),
                                        )
                                        .fill(act_fill)
                                        .stroke(egui::Stroke::new(1.0, pal.accent))
                                        .corner_radius(egui::CornerRadius::same(12)),
                                    )
                                    .on_hover_text(
                                        "Live model loaded by llama-swap. Click to Soft Unload VRAM without stopping the router.",
                                    )
                                    .clicked()
                                {
                                    self.trigger_soft_unload("");
                                }
                            }
                        }

                        // ZONE 4: BASE-DASHBOARD LIVE RPC STATUS / PRIMARY SECONDARY CONTROL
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
                            let (rpc_lbl, rpc_fill) = if rpc_active {
                                (
                                    format!("{prefix}: Active"),
                                    egui::Color32::from_rgb(16, 125, 78),
                                )
                            } else if checking {
                                (
                                    format!("{prefix}: Checking..."),
                                    egui::Color32::from_rgb(180, 120, 16),
                                )
                            } else if tele.rpc_endpoint.as_deref() == Some(rpc_ep.as_str())
                                && tele.rpc_online == Some(true)
                            {
                                (
                                    format!("{prefix}: Online"),
                                    egui::Color32::from_rgb(16, 125, 78),
                                )
                            } else {
                                (format!("{prefix}: Offline"), pal.btn_idle)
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
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(rpc_lbl)
                                            .size(11.5)
                                            .strong()
                                            .color(contrast_on(rpc_fill)),
                                    )
                                    .fill(rpc_fill)
                                    .corner_radius(egui::CornerRadius::same(14)),
                                )
                                .on_hover_text(rpc_tip)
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
                            ui.label(
                                egui::RichText::new("RPC: Disabled")
                                    .size(11.0)
                                    .color(pal.muted),
                            )
                            .on_hover_text(
                                "Secondary Node host is saved but disabled. Enable it in Edit Mode -> SETUP.",
                            );
                        }

                        }

                        // ZONE 5: TOOLS POPOVER BUTTON
                        ui.separator();
                        let tools_fill = if self.show_tools_menu {
                            pal.accent
                        } else {
                            pal.btn_idle
                        };
                        let tools_lbl = if self.show_tools_menu {
                            "Tools ^"
                        } else {
                            "Tools v"
                        };
                        let tools_resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new(tools_lbl)
                                    .strong()
                                    .color(contrast_on(tools_fill)),
                            )
                            .fill(tools_fill),
                        );
                        tools_btn_rect = Some(tools_resp.rect);
                        if tools_resp.clicked() {
                            self.show_tools_menu = !self.show_tools_menu;
                            if self.show_tools_menu {
                                tools_just_opened = true;
                            }
                        }
                    });
                });
            },
        );

        // TOOLS POPOVER OVERLAY
        if self.show_tools_menu
            && let Some(anchor) = tools_btn_rect
        {
            let pos = egui::pos2(anchor.left(), anchor.bottom() + 4.0);
            let mut close_menu = false;
            let area_resp = egui::Area::new(egui::Id::from(egui::ViewportId::ROOT).with("cc_header_tools_popover"))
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
                            let item_sz = egui::vec2(185.0, 26.0);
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
                                                self.status_msg =
                                                    format!("Launched {}.", sc.label);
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
}
#[cfg(feature = "plus")]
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