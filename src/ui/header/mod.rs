mod chrome;
#[cfg(feature = "plus")]
mod lan_zone;

#[cfg(feature = "plus")]
use chrome::services_dropdown_button;
use chrome::{compact_strip_card, strip_button, tools_dropdown_button};
use super::console::{console_notifier, llama_vp_id, owu_vp_id};
use super::fonts::semibold_family;
use super::nav::hamburger_toggle_button;
use super::theme::UiPalette;
use super::widgets::{dual_vram_meter, ghost_badge, resolve_telemetry_density, speed_telemetry_stack, status_dot_pill, telemetry_meter, telemetry_numbers_stack, TelemetryDensity};
use super::{effective_app_title, ControlCenterApp};
#[cfg(feature = "plus")]
use crate::runtime::{launch_mcpo, start_companion_service, stop_companion_service, stop_tracked_mcpo};
use crate::runtime::{launch_open_webui, launch_routing_set_detailed, run_bat_file, stop_tracked_backend, stop_tracked_frontend, ProcStatus};
#[cfg(feature = "plus")]
use crate::config::ThemeMode;
use crate::platform;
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
        #[cfg(feature = "plus")]
        let mut services_btn_rect: Option<egui::Rect> = None;
        #[cfg(feature = "plus")]
        let mut services_just_opened = false;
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

                    let stop_slot_w = 166.0;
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
                                        false,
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
                                #[cfg(feature = "plus")]
                                let (rpc_hint, woke_rpc) = self.ensure_secondary_rpc_ready_for_set(&set, init_pid.as_deref());
                                #[cfg(not(feature = "plus"))]
                                let rpc_hint: Option<bool> = None;
                                match launch_routing_set_detailed(
                                    &self.cfg,
                                    &set,
                                    init_pid.as_deref(),
                                    rpc_hint,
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
                                        #[cfg(feature = "plus")]
                                        if woke_rpc && out.rpc_endpoint.is_none() {
                                            self.send_secondary_auto_standby(ui.ctx());
                                        }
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
                                    Err(e) => {
                                        #[cfg(feature = "plus")]
                                        if woke_rpc {
                                            self.send_secondary_auto_standby(ui.ctx());
                                        }
                                        self.push_error(e);
                                    }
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

                        #[cfg(feature = "plus")]
                        {
                            let enabled_svcs: usize = self
                                .cfg
                                .companion_services
                                .iter()
                                .filter(|s| s.enabled && !s.name.trim().is_empty())
                                .count();
                            let total_svcs =
                                enabled_svcs + usize::from(self.cfg.enable_mcpo_toggle);
                            if total_svcs > 0 {
                                let running_comp: usize = self
                                    .cfg
                                    .companion_services
                                    .iter()
                                    .enumerate()
                                    .filter(|(ci, s)| {
                                        s.enabled
                                            && !s.name.trim().is_empty()
                                            && *ci < procs.companion_running.len()
                                            && procs.companion_running[*ci]
                                    })
                                    .count();
                                let running_svcs = running_comp
                                    + usize::from(self.cfg.enable_mcpo_toggle && procs.mcpo);
                                let svc_resp = services_dropdown_button(
                                    ui,
                                    pal,
                                    running_svcs,
                                    total_svcs,
                                    self.show_services_menu,
                                )
                                .on_hover_text(
                                    "Open companion services menu (start/stop services cleanly without crowding the header).",
                                );
                                services_btn_rect = Some(svc_resp.rect);
                                if svc_resp.clicked() {
                                    self.show_services_menu = !self.show_services_menu;
                                    if self.show_services_menu {
                                        services_just_opened = true;
                                    }
                                }
                            } else {
                                self.show_services_menu = false;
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
                                let err_lbl = if err_count > 0 {
                                    format!("Errors ({err_count})")
                                } else {
                                    "Errors".to_string()
                                };
                                let err_col = if err_count > 0 {
                                    egui::Color32::from_rgb(244, 63, 94)
                                } else {
                                    pal.accent
                                };
                                let err_active = self.show_error_log || err_count > 0;
                                if ui
                                    .add_sized(
                                        [82.0, 22.0],
                                        strip_button(pal, err_lbl, err_active, err_col),
                                    )
                                    .on_hover_text("Toggle bottom Error & Diagnostics Log panel.")
                                    .clicked()
                                {
                                    self.show_error_log = !self.show_error_log;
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

                    // Compute responsive single-row telemetry density (Bars default -> auto NumbersOnly when tight)
                    let mut bars_needed_w = 78.0_f32; // Tools button + margins
                    if let Some(gpu) = &tele.gpu_vram {
                        bars_needed_w += 162.0;
                        if gpu.shared_used_mib.is_some() {
                            bars_needed_w += 140.0;
                        }
                        bars_needed_w += gpu.extra_active_gpus().len() as f32 * 128.0;
                    } else {
                        bars_needed_w += 118.0;
                    }
                    if procs.llama {
                        bars_needed_w += 96.0;
                    }
                    if procs.llama && tele.swap_reachable {
                        bars_needed_w += if tele.running_models.is_empty() { 96.0 } else { 210.0 };
                    }
                    #[cfg(feature = "plus")]
                    {
                        if self.cfg.secondary_node.role == crate::config::NodeRole::Primary
                            && !self.cfg.secondary_node.host.trim().is_empty()
                        {
                            if let Some(rem) = self.current_remote_status() {
                                if rem.vram_total_mib > 0 || rem.vram_used_mib > 0 {
                                    bars_needed_w += 188.0;
                                    if rem.shared_used_mib.is_some() {
                                        bars_needed_w += 140.0;
                                    }
                                    if rem.mode == crate::config::SecondaryMode::Peer {
                                        bars_needed_w += 96.0;
                                    }
                                }
                                bars_needed_w += 275.0;
                                if rem.mode == crate::config::SecondaryMode::Peer
                                    && !rem.available_aliases.is_empty()
                                {
                                    bars_needed_w += 105.0;
                                }
                                if self.lan_reload_pending && procs.llama {
                                    bars_needed_w += 92.0;
                                }
                            } else {
                                bars_needed_w += 145.0;
                            }
                        } else if self.cfg.secondary_node.role == crate::config::NodeRole::Secondary
                        {
                            bars_needed_w += 210.0;
                        } else if self.cfg.secondary_node.rpc_endpoint().is_some() {
                            bars_needed_w += 135.0;
                        }
                    }
                    #[cfg(not(feature = "plus"))]
                    if self.cfg.secondary_node.rpc_endpoint().is_some() {
                        bars_needed_w += 135.0;
                    }
                    let full_needed_w = if self.cfg.show_vram_sparkline {
                        bars_needed_w + 36.0
                    } else {
                        bars_needed_w
                    };
                    self.telemetry_density = resolve_telemetry_density(
                        h_in,
                        self.telemetry_density,
                        bars_needed_w,
                        full_needed_w,
                        self.cfg.show_vram_sparkline,
                    );
                    let density = self.telemetry_density;
                    let allow_spark = density == TelemetryDensity::Full && self.cfg.show_vram_sparkline;

                    ui.horizontal_wrapped(|ui| {
                        // PRIMARY CLUSTER: LOCAL GPU TELEMETRY + PRIMARY PP/TG
                        if let Some(gpu) = &tele.gpu_vram {
                            let extra_gpus = gpu.extra_active_gpus();
                            let vram_prefix = if extra_gpus.is_empty() {
                                "Total VRAM"
                            } else {
                                "GPU0 Total"
                            };
                            let vram_val = if gpu.total_mib > 0 {
                                format!("{:.1}/{:.1} GB", gpu.used_gb(), gpu.total_gb())
                            } else {
                                format!("{:.1} GB", gpu.used_gb())
                            };
                            let llm_val = format!("{:.1} GB", gpu.llm_gb());
                            let llm_compact = format!("{:.1}G", gpu.llm_gb());
                            let os_other_mib = gpu.pooled_used_mib().saturating_sub(gpu.llm_vram_mib);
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
                                    "Total VRAM: {:.1} / {:.1} GB",
                                    gpu.pooled_used_mib() as f64 / 1024.0,
                                    gpu.pooled_total_mib() as f64 / 1024.0
                                ));
                                lines.join("\n")
                            } else if gpu.total_mib > 0 {
                                format!(
                                    "{}\nTotal VRAM: {} / {} MiB ({:.1} / {:.1} GB)",
                                    gpu.name,
                                    gpu.used_mib,
                                    gpu.total_mib,
                                    gpu.used_gb(),
                                    gpu.total_gb()
                                )
                            } else {
                                format!(
                                    "{}\nTotal VRAM: {} MiB ({:.1} GB)",
                                    gpu.name,
                                    gpu.used_mib,
                                    gpu.used_gb()
                                )
                            };
                            tip.push_str(&format!(
                                "\nLLM: {} MiB ({:.1} GB)\nOS / Other: {} MiB ({:.1} GB)",
                                gpu.llm_vram_mib,
                                gpu.llm_gb(),
                                os_other_mib,
                                os_other_mib as f64 / 1024.0
                            ));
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

                            if density == TelemetryDensity::NumbersOnly {
                                let compact_vram = if gpu.total_mib > 0 {
                                    format!("{:.1}/{:.1}G", gpu.used_gb(), gpu.total_gb())
                                } else {
                                    format!("{:.1}G", gpu.used_gb())
                                };
                                let compact_shd = gpu.shared_used_mib.map(|_| {
                                    let sh_used_gb = gpu.shared_used_gb().unwrap_or(0.0);
                                    if let Some(sh_tot_gb) =
                                        gpu.shared_total_gb().filter(|&g| g > 0.0)
                                    {
                                        format!("{sh_used_gb:.1}/{sh_tot_gb:.1}G")
                                    } else {
                                        format!("{sh_used_gb:.1}G")
                                    }
                                });
                                telemetry_numbers_stack(
                                    ui,
                                    pal,
                                    vram_prefix,
                                    &compact_vram,
                                    gpu.usage_ratio() as f32,
                                    Some("LLM"),
                                    Some(&llm_compact),
                                    Some(gpu.llm_vram_mib),
                                    compact_shd.as_ref().map(|_| "Shd"),
                                    compact_shd.as_deref(),
                                    gpu.shared_used_mib,
                                    130.0,
                                    &tip,
                                );
                                for d in extra_gpus {
                                    let d_lbl = format!("G{}", d.index);
                                    let d_val = if d.total_mib > 0 {
                                        format!("{:.1}/{:.1}G", d.used_gb(), d.total_gb())
                                    } else {
                                        format!("{:.1}G", d.used_gb())
                                    };
                                    telemetry_numbers_stack(
                                        ui,
                                        pal,
                                        &d_lbl,
                                        &d_val,
                                        d.usage_ratio() as f32,
                                        None,
                                        None,
                                        None,
                                        None,
                                        None,
                                        None,
                                        86.0,
                                        &tip,
                                    );
                                }
                            } else {
                                let vram_hist = if allow_spark {
                                    Some(self.vram_history.as_slice())
                                } else {
                                    None
                                };
                                dual_vram_meter(
                                    ui,
                                    pal,
                                    vram_prefix,
                                    &vram_val,
                                    gpu.usage_ratio() as f32,
                                    "LLM",
                                    &llm_val,
                                    gpu.llm_usage_ratio() as f32,
                                    gpu.llm_vram_mib,
                                    156.0,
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
                                    let sh_hist = if allow_spark {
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

                        // PRIMARY PP / TG IMMEDIATELY BESIDE PRIMARY VRAM/SHARED
                        if procs.llama {
                            let local_speed = crate::runtime::backend_speed_snapshot();
                            speed_telemetry_stack(ui, pal, &local_speed, "Primary");
                        }

                        // SECONDARY CLUSTER: SECONDARY VRAM/SHARED + SECONDARY PEER PP/TG
                        #[cfg(feature = "plus")]
                        self.render_primary_remote_telemetry(ui, pal, density);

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
                                let joined = names.join(", ");
                                let active_lbl = if density == TelemetryDensity::NumbersOnly
                                    && joined.len() > 20
                                {
                                    let short: String = joined.chars().take(18).collect();
                                    format!("{short}.. [Unload]")
                                } else {
                                    format!("Active: {joined}  [Soft Unload]")
                                };
                                if ui
                                    .add(strip_button(pal, active_lbl, true, pal.accent))
                                    .on_hover_text(format!(
                                        "Live model loaded by llama-swap: {joined}\nClick to Soft Unload VRAM without stopping the router."
                                    ))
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

        // SERVICES POPOVER OVERLAY (COMPANION SERVICES & MCPO)
        #[cfg(feature = "plus")]
        if self.show_services_menu
            && let Some(anchor) = services_btn_rect
        {
            let pos = egui::pos2(anchor.left().max(8.0), anchor.bottom() + 4.0);
            let area_resp = egui::Area::new(
                egui::Id::from(egui::ViewportId::ROOT).with("cc_header_services_popover"),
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
                        ui.set_min_width(215.0);
                        ui.spacing_mut().item_spacing.y = 5.0;

                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("COMPANION SERVICES")
                                    .size(9.5)
                                    .family(semibold_family())
                                    .color(pal.muted),
                            )
                            .selectable(false),
                        );

                        let comp_snap = self.cfg.companion_services.clone();
                        for (ci, svc) in comp_snap.iter().enumerate() {
                            if !svc.enabled || svc.name.trim().is_empty() {
                                continue;
                            }
                            let is_on = ci < procs.companion_running.len()
                                && procs.companion_running[ci];
                            let tag = if svc.check_port > 0 {
                                format!(" (:{})", svc.check_port)
                            } else if !svc.check_process.trim().is_empty() {
                                format!(" [{}]", svc.check_process.trim())
                            } else {
                                String::new()
                            };
                            let lbl = format!("{}{tag}", svc.name);
                            let tip = if is_on {
                                format!("Click to stop {}", svc.name)
                            } else {
                                format!("Click to start {}", svc.name)
                            };
                            ui.horizontal(|ui| {
                                if status_dot_pill(ui, pal, &lbl, is_on, emerald, &tip).clicked() {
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
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(if is_on { "ON" } else { "OFF" })
                                                    .size(9.5)
                                                    .family(semibold_family())
                                                    .color(if is_on { emerald } else { pal.muted }),
                                            )
                                            .selectable(false),
                                        );
                                    },
                                );
                            });
                        }

                        if self.cfg.enable_mcpo_toggle {
                            let mcpo_lbl = format!("mcpo (:{})", self.cfg.mcpo_port);
                            ui.horizontal(|ui| {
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
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(if procs.mcpo { "ON" } else { "OFF" })
                                                    .size(9.5)
                                                    .family(semibold_family())
                                                    .color(if procs.mcpo { emerald } else { pal.muted }),
                                            )
                                            .selectable(false),
                                        );
                                    },
                                );
                            });
                        }
                    });
            });

            let esc = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
            if esc || (!services_just_opened && area_resp.response.clicked_elsewhere()) {
                self.show_services_menu = false;
            }
        }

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
}
