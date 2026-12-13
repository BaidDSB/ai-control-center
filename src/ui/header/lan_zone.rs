use crate::config::{NodeRole, RpcBackendKind, SecondaryMode};
use crate::runtime::ProcStatus;
use crate::ui::theme::{contrast_on, UiPalette};
use crate::ui::widgets::{dual_vram_meter, speed_telemetry_stack, telemetry_meter, telemetry_numbers_stack, TelemetryDensity};
use crate::ui::ControlCenterApp;
use eframe::egui;
use std::sync::atomic::Ordering;

impl ControlCenterApp {
    pub(super) fn render_primary_remote_telemetry(
        &self,
        ui: &mut egui::Ui,
        pal: UiPalette,
        density: TelemetryDensity,
    ) {
        if self.cfg.secondary_node.role != NodeRole::Primary {
            return;
        }
        let Some(rem) = self.current_remote_status() else {
            return;
        };
        if rem.vram_total_mib == 0 && rem.vram_used_mib == 0 {
            return;
        }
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
            (rem.vram_used_mib as f32 / rem.vram_total_mib as f32).clamp(0.0, 1.0)
        };
        let vram_lbl = format!("{lbl_prefix} Total VRAM");
        let vram_val = if rem.vram_total_mib > 0 {
            format!(
                "{:.1}/{:.1} GB",
                rem.vram_used_mib as f64 / 1024.0,
                rem.vram_total_mib as f64 / 1024.0
            )
        } else {
            format!("{:.1} GB", rem.vram_used_mib as f64 / 1024.0)
        };
        let llm_ratio = if rem.vram_total_mib == 0 {
            0.0
        } else {
            (rem.llm_vram_mib as f32 / rem.vram_total_mib as f32).clamp(0.0, 1.0)
        };
        let llm_val = format!("{:.1} GB", rem.llm_vram_mib as f64 / 1024.0);
        let llm_compact = format!("{:.1}G", rem.llm_vram_mib as f64 / 1024.0);
        let os_other_mib = rem.vram_used_mib.saturating_sub(rem.llm_vram_mib);
        let mode_desc = if rem.mode == SecondaryMode::Rpc {
            format!("RPC ({})", rem.rpc_backend.label())
        } else {
            rem.mode.label().to_string()
        };
        let mut tip = format!(
            "{lbl_prefix} ({}) \u{2014} Mode: {mode_desc}\nTotal VRAM: {} / {} MiB ({:.1} / {:.1} GB)\nLLM: {} MiB ({:.1} GB)\nOS / Other: {} MiB ({:.1} GB)",
            rem.gpu_name,
            rem.vram_used_mib,
            rem.vram_total_mib,
            rem.vram_used_mib as f64 / 1024.0,
            rem.vram_total_mib as f64 / 1024.0,
            rem.llm_vram_mib,
            rem.llm_vram_mib as f64 / 1024.0,
            os_other_mib,
            os_other_mib as f64 / 1024.0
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
        if density == TelemetryDensity::NumbersOnly {
            let compact_lbl = format!("{lbl_prefix} Total VRAM");
            let compact_vram = if rem.vram_total_mib > 0 {
                format!(
                    "{:.1}/{:.1}G",
                    rem.vram_used_mib as f64 / 1024.0,
                    rem.vram_total_mib as f64 / 1024.0
                )
            } else {
                format!("{:.1}G", rem.vram_used_mib as f64 / 1024.0)
            };
            let compact_shd = rem.shared_used_mib.map(|su| {
                if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                    format!("{:.1}/{:.1}G", su as f64 / 1024.0, st as f64 / 1024.0)
                } else {
                    format!("{:.1}G", su as f64 / 1024.0)
                }
            });
            let stack_w =
                (148.0 + (lbl_prefix.len().saturating_sub(3) as f32 * 5.2)).clamp(148.0, 186.0);
            telemetry_numbers_stack(
                ui,
                pal,
                &compact_lbl,
                &compact_vram,
                ratio,
                Some("LLM"),
                Some(&llm_compact),
                Some(rem.llm_vram_mib),
                compact_shd.as_ref().map(|_| "Shd"),
                compact_shd.as_deref(),
                rem.shared_used_mib,
                stack_w,
                &tip,
            );
        } else {
            let allow_spark = density == TelemetryDensity::Full && self.cfg.show_vram_sparkline;
            let vram_hist = if allow_spark {
                Some(self.remote_vram_history.as_slice())
            } else {
                None
            };
            let meter_w =
                (172.0 + (lbl_prefix.len().saturating_sub(3) as f32 * 5.5)).clamp(172.0, 212.0);
            dual_vram_meter(
                ui,
                pal,
                &vram_lbl,
                &vram_val,
                ratio,
                "LLM",
                &llm_val,
                llm_ratio,
                rem.llm_vram_mib,
                meter_w,
                vram_hist,
                &tip,
            );

            if let Some(su) = rem.shared_used_mib {
                let sh_val = if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                    format!("{:.1}/{:.1} GB", su as f64 / 1024.0, st as f64 / 1024.0)
                } else {
                    format!("{:.1} GB", su as f64 / 1024.0)
                };
                let sh_ratio = if let Some(st) = rem.shared_total_mib.filter(|&v| v > 0) {
                    (su as f32 / st as f32).clamp(0.0, 1.0)
                } else {
                    (su as f32 / 4096.0).clamp(0.0, 1.0)
                };
                let sh_hist = if allow_spark {
                    Some(self.remote_shared_history.as_slice())
                } else {
                    None
                };
                telemetry_meter(ui, pal, "Shared", &sh_val, sh_ratio, 134.0, sh_hist, &tip);
            }
        }

        // Peer-mode Secondary PP / TG paired immediately after Secondary VRAM/Shared
        if rem.mode == SecondaryMode::Peer {
            let rem_speed = rem.peer_speed_snapshot();
            speed_telemetry_stack(ui, pal, &rem_speed, &format!("{lbl_prefix} Peer"));
        }
    }

    pub(super) fn render_primary_lan_zone4(
        &mut self,
        ui: &mut egui::Ui,
        pal: UiPalette,
        procs: &mut ProcStatus,
    ) -> bool {
        if self.cfg.secondary_node.role == NodeRole::Secondary {
            return self.render_secondary_local_rpc_zone4(ui, pal, procs);
        }
        if self.cfg.secondary_node.role != NodeRole::Primary {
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

            let sb_active = rem.mode == SecondaryMode::Standby;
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

            let peer_active = rem.mode == SecondaryMode::Peer;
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

            let rpc_active = rem.mode == SecondaryMode::Rpc;
            let has_ik = rem
                .available_rpc_backends
                .iter()
                .any(|b| b.eq_ignore_ascii_case("ik_llama"))
                || (rpc_active && rem.rpc_backend == RpcBackendKind::IkLlama);
            let rpc_green = egui::Color32::from_rgb(16, 125, 78);

            if has_ik {
                let llama_on = rpc_active && rem.rpc_backend == RpcBackendKind::LlamaCpp;
                let llama_fill = if llama_on { rpc_green } else { pal.btn_idle };
                let llama_lbl = if locked && llama_on {
                    "RPC: llama [Locked]"
                } else {
                    "RPC: llama"
                };
                let llama_btn = ui
                    .add_enabled(
                        !busy && (!locked || llama_on),
                        egui::Button::new(
                            egui::RichText::new(llama_lbl)
                                .size(11.0)
                                .strong()
                                .color(contrast_on(llama_fill)),
                        )
                        .fill(llama_fill),
                    )
                    .on_hover_text("Start llama.cpp ggml-rpc-server on Secondary")
                    .on_disabled_hover_text(lock_tip);
                if llama_btn.clicked() && !llama_on {
                    self.send_primary_mode_cmd(
                        ui.ctx(),
                        "/mode/rpc",
                        Some(r#"{"backend":"llama_cpp"}"#.to_string()),
                        "RPC (llama.cpp)",
                    );
                }

                let ik_on = rpc_active && rem.rpc_backend == RpcBackendKind::IkLlama;
                let ik_fill = if ik_on {
                    egui::Color32::from_rgb(14, 116, 100)
                } else {
                    pal.btn_idle
                };
                let ik_lbl = if locked && ik_on {
                    "RPC: ik [Locked]"
                } else {
                    "RPC: ik"
                };
                let ik_btn = ui
                    .add_enabled(
                        !busy && (!locked || ik_on),
                        egui::Button::new(
                            egui::RichText::new(ik_lbl)
                                .size(11.0)
                                .strong()
                                .color(contrast_on(ik_fill)),
                        )
                        .fill(ik_fill),
                    )
                    .on_hover_text("Start ik_llama.cpp rpc-server on Secondary")
                    .on_disabled_hover_text(lock_tip);
                if ik_btn.clicked() && !ik_on {
                    self.send_primary_mode_cmd(
                        ui.ctx(),
                        "/mode/rpc",
                        Some(r#"{"backend":"ik_llama"}"#.to_string()),
                        "RPC (ik_llama.cpp)",
                    );
                }
            } else {
                let rpc_fill = if rpc_active { rpc_green } else { pal.btn_idle };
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

    fn render_secondary_local_rpc_zone4(
        &mut self,
        ui: &mut egui::Ui,
        pal: UiPalette,
        procs: &mut ProcStatus,
    ) -> bool {
        let has_llama = !self.cfg.secondary_node.rpc_server_exe.trim().is_empty();
        let has_ik = !self.cfg.secondary_node.ik_rpc_server_exe.trim().is_empty();
        if !has_llama && !has_ik {
            return false;
        }

        ui.separator();
        let locked = self.is_secondary_rpc_locked();
        let lock_tip = "Locked by active Primary RPC session";
        let rpc_green = egui::Color32::from_rgb(16, 125, 78);

        ui.label(egui::RichText::new("Local Mode:").size(11.0).strong().color(pal.muted));

        let sb_active = !procs.rpc_server && !procs.llama;
        let sb_fill = if sb_active { pal.accent } else { pal.btn_idle };
        if ui
            .add_enabled(
                !locked,
                egui::Button::new(
                    egui::RichText::new("Standby")
                        .size(11.0)
                        .strong()
                        .color(contrast_on(sb_fill)),
                )
                .fill(sb_fill),
            )
            .on_disabled_hover_text(lock_tip)
            .clicked()
            && !sb_active
        {
            self.switch_local_secondary_standby(procs);
        }

        if has_llama {
            let on = procs.rpc_server && self.active_secondary_rpc_backend == RpcBackendKind::LlamaCpp;
            let fill = if on { rpc_green } else { pal.btn_idle };
            let lbl = if has_ik { "RPC: llama" } else { "RPC" };
            if ui
                .add_enabled(
                    !locked || on,
                    egui::Button::new(
                        egui::RichText::new(lbl)
                            .size(11.0)
                            .strong()
                            .color(contrast_on(fill)),
                    )
                    .fill(fill),
                )
                .on_hover_text("Start local llama.cpp RPC server on this machine")
                .on_disabled_hover_text(lock_tip)
                .clicked()
                && !on
            {
                self.switch_local_secondary_rpc(procs, RpcBackendKind::LlamaCpp);
            }
        }

        if has_ik {
            let on = procs.rpc_server && self.active_secondary_rpc_backend == RpcBackendKind::IkLlama;
            let fill = if on {
                egui::Color32::from_rgb(14, 116, 100)
            } else {
                pal.btn_idle
            };
            if ui
                .add_enabled(
                    !locked || on,
                    egui::Button::new(
                        egui::RichText::new("RPC: ik")
                            .size(11.0)
                            .strong()
                            .color(contrast_on(fill)),
                    )
                    .fill(fill),
                )
                .on_hover_text("Start local ik_llama.cpp RPC server on this machine")
                .on_disabled_hover_text(lock_tip)
                .clicked()
                && !on
            {
                self.switch_local_secondary_rpc(procs, RpcBackendKind::IkLlama);
            }
        }
        true
    }
}