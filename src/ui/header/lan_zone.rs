use crate::ui::theme::{contrast_on, UiPalette};
use crate::ui::widgets::telemetry_meter;
use crate::ui::ControlCenterApp;
use crate::runtime::ProcStatus;
use eframe::egui;
use std::sync::atomic::Ordering;

impl ControlCenterApp {
    pub(super) fn render_primary_remote_telemetry(&self, ui: &mut egui::Ui, pal: UiPalette) {
        if self.cfg.secondary_node.role != crate::config::NodeRole::Primary {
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
        let vram_lbl = format!("{lbl_prefix} VRAM");
        let vram_val = if rem.vram_total_mib > 0 {
            format!(
                "{:.1}/{:.1} GB",
                rem.vram_used_mib as f64 / 1024.0,
                rem.vram_total_mib as f64 / 1024.0
            )
        } else {
            format!("{:.1} GB", rem.vram_used_mib as f64 / 1024.0)
        };
        let mut tip = format!(
            "{lbl_prefix} ({}) \u{2014} Mode: {}\nDedicated: {} / {} MiB",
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

        let vram_hist = if self.cfg.show_vram_sparkline {
            Some(self.remote_vram_history.as_slice())
        } else {
            None
        };
        let meter_w = (138.0 + (lbl_prefix.len().saturating_sub(3) as f32 * 5.5)).clamp(138.0, 178.0);

        ui.separator();
        telemetry_meter(ui, pal, &vram_lbl, &vram_val, ratio, meter_w, vram_hist, &tip);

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
            let sh_hist = if self.cfg.show_vram_sparkline {
                Some(self.remote_shared_history.as_slice())
            } else {
                None
            };
            telemetry_meter(ui, pal, "Shared", &sh_val, sh_ratio, 134.0, sh_hist, &tip);
        }
    }

    pub(super) fn render_primary_lan_zone4(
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
