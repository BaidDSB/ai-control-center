//! MODULE: src/ui/views/header_telemetry.rs
//! OWNS: Top Bar Strip 2 (Dual Total/LLM VRAM bar, sparkline, Shared GPU, PP/TG, Auto-Unload, Plus LAN).
//! DEPENDS_ON: app, config, eframe::egui, ui::kit
//! INVARIANTS: Handles 0 MiB GPUs cleanly; Plus LAN controls strictly respect 423 RPC lock indicator.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::config::{format_mm_ss, parse_mm_ss};
use crate::ui::kit::{
    Palette, TelemetryMeterSpec, capsule_switch, mini_sparkline, speed_readout_pill,
    status_dot_pill, strip_button, telemetry_meter_bar,
};
use eframe::egui::{self, RichText, Ui, Vec2};

#[cfg(feature = "plus")]
use crate::config::{NodeRole, RpcBackendKind, SecondaryMode};

/// Renders Strip 2: live local GPU/Shared/Speed telemetry, Auto-Unload `MM:SS`, and Plus LAN controls.
pub(super) fn draw_telemetry_strip(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(7.0, 4.0);

        // 1. Primary GPU Dual Total + LLM Dedicated VRAM bar
        let g = &state.gpu;
        let vram_text = if g.total_mib > 0 {
            if g.llm_vram_mib > 0 {
                format!("{:.1}/{:.0}G (LLM {:.1}G)", g.used_gb(), g.total_gb(), g.llm_gb())
            } else {
                format!("{:.1}/{:.0} GiB", g.used_gb(), g.total_gb())
            }
        } else {
            "No GPU".to_string()
        };
        let vram_tip = format!(
            "{}\nTotal VRAM: {:.2} / {:.2} GiB\nLLM Dedicated: {:.2} GiB\nOS / Other: {:.2} GiB",
            if g.name.is_empty() {
                state.patch.effective_hardware_label()
            } else {
                g.name.as_str()
            },
            g.used_gb(),
            g.total_gb(),
            g.llm_gb(),
            g.os_other_gb()
        );
        let ratio = g.usage_ratio() as f32;
        let fill_col = if ratio > 0.92 {
            pal.danger
        } else if ratio > 0.78 {
            pal.warning
        } else {
            pal.accent
        };
        telemetry_meter_bar(
            ui,
            pal,
            &TelemetryMeterSpec {
                label: "VRAM",
                value_text: &vram_text,
                fill_ratio: ratio,
                secondary_ratio: (g.llm_vram_mib > 0).then_some(g.llm_usage_ratio() as f32),
                fill_color: fill_col,
                secondary_color: pal.success,
                width: if g.llm_vram_mib > 0 { 196.0 } else { 142.0 },
                tooltip: &vram_tip,
            },
        );

        if state.cfg.ui.show_vram_sparkline {
            mini_sparkline(ui, pal, &state.vram_history, fill_col, Vec2::new(54.0, 22.0));
        }

        // 2. Shared GPU / System RAM spill bar
        if g.shared_total_mib > 0 {
            let shd_ratio = (g.shared_used_mib as f32 / g.shared_total_mib as f32).clamp(0.0, 1.0);
            let shd_text = format!("{:.1}/{:.0}G", g.shared_used_gb(), g.shared_total_gb());
            let shd_tip = format!(
                "Shared GPU: {:.2} / {:.1} GiB\nSystem RAM: {:.1} / {:.1} GiB",
                g.shared_used_gb(),
                g.shared_total_gb(),
                g.sys_ram_used_mib as f64 / 1024.0,
                g.sys_ram_total_mib as f64 / 1024.0
            );
            telemetry_meter_bar(
                ui,
                pal,
                &TelemetryMeterSpec {
                    label: "Shd",
                    value_text: &shd_text,
                    fill_ratio: shd_ratio,
                    secondary_ratio: None,
                    fill_color: pal.info,
                    secondary_color: pal.info,
                    width: 112.0,
                    tooltip: &shd_tip,
                },
            );
        }

        // 3. Extra active local GPUs (>= 256 MiB)
        for dev in g.extra_active_gpus() {
            let lbl = format!("GPU{}", dev.index);
            let txt = format!(
                "{:.1}/{:.0}G",
                dev.used_mib as f64 / 1024.0,
                dev.total_mib as f64 / 1024.0
            );
            telemetry_meter_bar(
                ui,
                pal,
                &TelemetryMeterSpec {
                    label: &lbl,
                    value_text: &txt,
                    fill_ratio: dev.usage_ratio() as f32,
                    secondary_ratio: None,
                    fill_color: pal.accent,
                    secondary_color: pal.accent,
                    width: 108.0,
                    tooltip: &dev.name,
                },
            );
        }

        // 4. Live PP / TG throughput pill
        let speed = state.process.current_speed();
        speed_readout_pill(ui, pal, speed.pp_tps, speed.tg_tps, speed.active);

        // 5. Global Auto-Unload MM:SS control
        draw_auto_unload_control(ui, state, pal, actions);

        // 6. Core one-shot RPC probe indicator (when Secondary enabled in Standalone/Core)
        #[cfg(not(feature = "plus"))]
        if state.cfg.secondary.rpc_endpoint().is_some() {
            let (lbl, active, col) = match state.rpc_online {
                Some(true) => ("RPC Online", true, pal.success),
                Some(false) => ("RPC Offline", false, pal.danger),
                None => ("RPC ?", false, pal.text_muted),
            };
            status_dot_pill(ui, pal, lbl, active, col);
            if strip_button(ui, pal, "Probe", false).clicked() {
                actions.push(AppAction::ProbeRpcOnce);
            }
        }

        // 7. Plus Primary <-> Secondary live LAN strip
        #[cfg(feature = "plus")]
        draw_plus_lan_strip(ui, state, pal, actions);
    });
}

fn draw_auto_unload_control(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let mut enabled = state.cfg.ui.auto_unload_enabled;
    ui.label(RichText::new("Idle").size(11.0).color(pal.text_muted));
    if capsule_switch(ui, pal, &mut enabled)
        .on_hover_text("Global Auto-Unload idle timer (syncs llama-swap ttl & direct mode)")
        .changed()
    {
        actions.push(AppAction::SetAutoUnload {
            enabled,
            seconds: state.cfg.ui.auto_unload_seconds,
        });
    }

    if enabled {
        let buf_id = ui.make_persistent_id("hdr_auto_unload_mmss");
        let canonical = format_mm_ss(state.cfg.ui.auto_unload_seconds);
        let mut buf = ui.data_mut(|d| d.get_temp::<String>(buf_id).unwrap_or_else(|| canonical.clone()));
        let edit = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .desired_width(44.0)
                .font(egui::TextStyle::Monospace),
        );
        if !edit.has_focus() && buf != canonical {
            buf = canonical;
        }
        let committed = edit.lost_focus()
            || (edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if committed
            && let Some(secs) = parse_mm_ss(&buf)
        {
            actions.push(AppAction::SetAutoUnload {
                enabled: true,
                seconds: secs,
            });
            buf = format_mm_ss(secs);
        }
        ui.data_mut(|d| d.insert_temp(buf_id, buf));
    }
}

#[cfg(feature = "plus")]
fn draw_plus_lan_strip(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    match state.cfg.secondary.role {
        NodeRole::Standalone => {
            if state.cfg.secondary.rpc_endpoint().is_some() {
                let (lbl, on, col) = match state.rpc_online {
                    Some(true) => ("RPC Online", true, pal.success),
                    Some(false) => ("RPC Offline", false, pal.danger),
                    None => ("RPC ?", false, pal.text_muted),
                };
                status_dot_pill(ui, pal, lbl, on, col);
                if strip_button(ui, pal, "Probe", false).clicked() {
                    actions.push(AppAction::ProbeRpcOnce);
                }
            }
        }
        NodeRole::Secondary => {
            let locked = state
                .secondary_server
                .as_ref()
                .is_some_and(|s| s.is_rpc_locked());
            let lbl = if locked {
                "Secondary (RPC Locked)"
            } else {
                "Secondary Listening"
            };
            status_dot_pill(ui, pal, lbl, true, if locked { pal.warning } else { pal.info });
            if locked && strip_button(ui, pal, "Force Unlock", false).clicked() {
                actions.push(AppAction::LanForceUnlock);
            }
        }
        NodeRole::Primary => {
            if !state.cfg.secondary.enabled {
                return;
            }
            let node_name = if state.cfg.secondary.label.trim().is_empty() {
                "Secondary"
            } else {
                state.cfg.secondary.label.trim()
            };
            if let Some(rem) = state.remote_status.as_ref().filter(|_| state.remote_online) {
                let mode_tag = match rem.mode {
                    SecondaryMode::Standby => "Standby".to_string(),
                    SecondaryMode::Peer => format!("Peer {}", rem.loaded_model_alias),
                    SecondaryMode::Rpc => format!("RPC ({})", rem.rpc_backend.short_label()),
                };
                let pill_lbl = format!("{node_name}: {mode_tag}");
                let col = match rem.mode {
                    SecondaryMode::Standby => pal.text_secondary,
                    SecondaryMode::Peer => pal.info,
                    SecondaryMode::Rpc => pal.success,
                };
                status_dot_pill(ui, pal, &pill_lbl, true, col);

                if rem.vram_total_mib > 0 {
                    let r_val = format!(
                        "{:.1}/{:.0}G",
                        rem.vram_used_mib as f64 / 1024.0,
                        rem.vram_total_mib as f64 / 1024.0
                    );
                    let r_tip = format!(
                        "{}\nRemote Total: {:.2}/{:.1} GiB | LLM: {:.2} GiB",
                        rem.gpu_name,
                        rem.vram_used_mib as f64 / 1024.0,
                        rem.vram_total_mib as f64 / 1024.0,
                        rem.llm_vram_mib as f64 / 1024.0
                    );
                    telemetry_meter_bar(
                        ui,
                        pal,
                        &TelemetryMeterSpec {
                            label: "Rem",
                            value_text: &r_val,
                            fill_ratio: (rem.vram_used_mib as f32 / rem.vram_total_mib as f32),
                            secondary_ratio: (rem.llm_vram_mib > 0)
                                .then_some(rem.llm_vram_mib as f32 / rem.vram_total_mib as f32),
                            fill_color: pal.accent,
                            secondary_color: pal.success,
                            width: 110.0,
                            tooltip: &r_tip,
                        },
                    );
                }

                if rem.mode == SecondaryMode::Peer {
                    speed_readout_pill(ui, pal, rem.pp_tps, rem.tg_tps, false);
                }

                if !rem.rpc_locked {
                    if strip_button(ui, pal, "Standby", rem.mode == SecondaryMode::Standby).clicked()
                    {
                        actions.push(AppAction::LanSetStandby);
                    }
                    if strip_button(ui, pal, "Peer", rem.mode == SecondaryMode::Peer).clicked() {
                        actions.push(AppAction::LanSetPeer(None));
                    }
                    if strip_button(
                        ui,
                        pal,
                        "RPC",
                        rem.mode == SecondaryMode::Rpc
                            && rem.rpc_backend == RpcBackendKind::LlamaCpp,
                    )
                    .clicked()
                    {
                        actions.push(AppAction::LanSetRpc(RpcBackendKind::LlamaCpp));
                    }
                    if rem.available_rpc_backends.contains(&RpcBackendKind::IkLlama)
                        && strip_button(
                            ui,
                            pal,
                            "RPC-ik",
                            rem.mode == SecondaryMode::Rpc
                                && rem.rpc_backend == RpcBackendKind::IkLlama,
                        )
                        .clicked()
                    {
                        actions.push(AppAction::LanSetRpc(RpcBackendKind::IkLlama));
                    }
                } else {
                    status_dot_pill(ui, pal, "RPC Locked", true, pal.warning);
                }
            } else {
                status_dot_pill(ui, pal, &format!("{node_name}: Offline"), false, pal.danger);
            }
        }
    }
}