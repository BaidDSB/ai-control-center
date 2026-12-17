//! MODULE: src/ui/views/setup_lan.rs
//! OWNS: Centralized Secondary LAN RPC & Plus Primary <-> Secondary orchestration setup page.
//! DEPENDS_ON: app::{AppAction, AppState}, config, eframe::egui, ui::kit
//! INVARIANTS: Never runs periodic probes; dual-port test and RPC probe fire only on explicit click.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppPage, AppState};
use crate::config::RpcFallbackPolicy;
use crate::ui::kit::{
    Palette, capsule_switch, elevated_card_frame, property_row, section_disclosure,
    segmented_control, strip_button,
};
use eframe::egui::{self, RichText, Ui};

#[cfg(feature = "plus")]
use crate::config::{NodeRole, RpcBackendKind};
#[cfg(feature = "plus")]
use crate::platform::copy_to_clipboard;
#[cfg(feature = "plus")]
use crate::ui::kit::path_picker_row;

/// Renders the `Setup: LAN & Nodes` workspace page.
pub fn draw_setup_lan(
    ui: &mut Ui,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        if strip_button(ui, pal, "<- Back to Main", false).clicked() {
            actions.push(AppAction::SetPage(AppPage::Dashboard));
        }
        ui.label(RichText::new("Setup: Secondary LAN & RPC GPU Pooling").size(16.0).strong().color(pal.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if state.has_unsaved_changes() && strip_button(ui, pal, "\u{2022} Save Changes", true).clicked() {
                actions.push(AppAction::SaveConfig);
            }
            #[cfg(feature = "plus")]
            if state.cfg.secondary.role == NodeRole::Primary
                && strip_button(ui, pal, "Test Dual-Port (Ctrl + RPC)", false).clicked()
            {
                actions.push(AppAction::LanTestDualPort);
            }
            if strip_button(ui, pal, "Probe RPC Port", false).clicked() {
                actions.push(AppAction::ProbeRpcOnce);
            }
        });
    });

    if !state.dual_port_summary.is_empty() {
        ui.add_space(4.0);
        elevated_card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new(&state.dual_port_summary)
                    .size(12.0)
                    .color(pal.info),
            );
        });
    }
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("setup_lan_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let sec = &mut state.cfg.secondary;

            section_disclosure(ui, pal, "lan_core", "Secondary RPC Connection", None, true, |ui| {
                property_row(
                    ui,
                    pal,
                    "Enable Secondary Node",
                    "Master switch for Secondary LAN RPC pooling.",
                    "",
                    |ui| {
                        capsule_switch(ui, pal, &mut sec.enabled);
                    },
                );

                #[cfg(feature = "plus")]
                property_row(
                    ui,
                    pal,
                    "Machine Role (Plus)",
                    "Primary controls Secondary over LAN; Secondary listens for mode commands.",
                    "",
                    |ui| {
                        segmented_control(
                            ui,
                            pal,
                            &mut sec.role,
                            &[
                                (NodeRole::Standalone, "Standalone"),
                                (NodeRole::Primary, "Primary"),
                                (NodeRole::Secondary, "Secondary"),
                            ],
                        );
                    },
                );

                property_row(ui, pal, "Display Label", "Name shown in the live header strip.", "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut sec.label).desired_width(180.0));
                });
                property_row(ui, pal, "Secondary Host / IP", "LAN IP or hostname of the Secondary machine.", "", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut sec.host)
                            .hint_text("e.g. 192.168.1.50")
                            .desired_width(180.0),
                    );
                });
                property_row(ui, pal, "RPC Port", "ggml-rpc-server / rpc-server TCP port (default 50052).", "", |ui| {
                    ui.add(egui::DragValue::new(&mut sec.rpc_port).range(1..=65535));
                });
                property_row(
                    ui,
                    pal,
                    "Default Fallback Policy",
                    "Auto strips --rpc & multi-GPU flags offline; Strict blocks launch.",
                    "",
                    |ui| {
                        segmented_control(
                            ui,
                            pal,
                            &mut sec.rpc_fallback,
                            &[
                                (RpcFallbackPolicy::Auto, "Auto Fallback"),
                                (RpcFallbackPolicy::Strict, "Strict"),
                            ],
                        );
                    },
                );
            });

            #[cfg(feature = "plus")]
            {
                ui.add_space(6.0);
                section_disclosure(
                    ui,
                    pal,
                    "lan_plus_auth",
                    "Plus LAN Control & Security",
                    None,
                    sec.role != NodeRole::Standalone,
                    |ui| {
                        property_row(ui, pal, "Control Port", "HTTP control plane port (default 11450).", "", |ui| {
                            ui.add(egui::DragValue::new(&mut sec.control_port).range(1..=65535));
                        });
                        property_row(ui, pal, "Peer Port", "Secondary llama-swap Peer port (default 8080).", "", |ui| {
                            ui.add(egui::DragValue::new(&mut sec.peer_port).range(1..=65535));
                        });
                        property_row(ui, pal, "Shared Auth Token", "Bearer token required on both Primary & Secondary.", "", |ui| {
                            if strip_button(ui, pal, "Copy", false).on_hover_text("Copy token to clipboard").clicked() {
                                copy_to_clipboard(&sec.auth_token);
                                actions.push(AppAction::SetStatus("Copied LAN auth token to clipboard.".into()));
                            }
                            if strip_button(ui, pal, "Generate", false).on_hover_text("Generate a new 32-char hex Bearer secret").clicked() {
                                sec.auth_token = generate_auth_token();
                                actions.push(AppAction::SetStatus("Generated new LAN auth token (Save & copy to other PC).".into()));
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut sec.auth_token)
                                    .password(true)
                                    .desired_width(180.0),
                            );
                        });
                        if sec.role == NodeRole::Secondary {
                            property_row(ui, pal, "Bind IP", "Interface for Secondary control & RPC servers.", "", |ui| {
                                ui.add(egui::TextEdit::singleline(&mut sec.bind_ip).desired_width(160.0));
                            });
                            property_row(
                                ui,
                                pal,
                                "Allowed Primary IP",
                                "Optional IP allowlist (leave blank to rely on Bearer token).",
                                "",
                                |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut sec.allowed_primary_ip)
                                            .desired_width(160.0),
                                    );
                                },
                            );
                        }
                    },
                );

                ui.add_space(6.0);
                section_disclosure(
                    ui,
                    pal,
                    "lan_plus_worker",
                    "Secondary RPC Worker Binaries & Pre-RPC Cleanup",
                    None,
                    sec.role == NodeRole::Secondary,
                    |ui| {
                        path_picker_row(ui, pal, "llama.cpp RPC Exe", &mut sec.llama_rpc_exe, false);
                        path_picker_row(ui, pal, "ik_llama RPC Exe", &mut sec.ik_rpc_exe, false);
                        property_row(ui, pal, "Default RPC Backend", "", "", |ui| {
                            segmented_control(
                                ui,
                                pal,
                                &mut sec.active_rpc_backend,
                                &[
                                    (RpcBackendKind::LlamaCpp, "llama.cpp"),
                                    (RpcBackendKind::IkLlama, "ik_llama"),
                                ],
                            );
                        });
                        property_row(ui, pal, "Enable RPC Cache (-c)", "Caches remote tensors in Secondary RAM.", "", |ui| {
                            capsule_switch(ui, pal, &mut sec.rpc_enable_cache);
                        });
                        property_row(
                            ui,
                            pal,
                            "Pre-RPC App Cleanup",
                            "Opt-in: closes listed GPU apps on Secondary right before starting RPC.",
                            "",
                            |ui| {
                                capsule_switch(ui, pal, &mut sec.pre_rpc_cleanup_enabled);
                            },
                        );
                        if sec.pre_rpc_cleanup_enabled {
                            let mut csv = sec.pre_rpc_close_processes.join(", ");
                            property_row(
                                ui,
                                pal,
                                "Processes (comma-sep)",
                                "e.g. chrome.exe, msedge.exe",
                                "",
                                |ui| {
                                    if ui
                                        .add(egui::TextEdit::singleline(&mut csv).desired_width(240.0))
                                        .changed()
                                    {
                                        sec.pre_rpc_close_processes = csv
                                            .split(',')
                                            .map(str::trim)
                                            .filter(|s| !s.is_empty())
                                            .map(String::from)
                                            .collect();
                                    }
                                },
                            );
                        }
                    },
                );
            }
        });
}
#[cfg(feature = "plus")]
fn generate_auth_token() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut s1 = (nanos as u64) ^ (u64::from(std::process::id()) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut s2 = ((nanos >> 64) as u64) ^ 0xBF58_476D_1CE4_E5B9;
    let mut next = || {
        let mut x = s1;
        let y = s2;
        s1 = y;
        x ^= x << 23;
        s2 = x ^ y ^ (x >> 17) ^ (y >> 26);
        s2.wrapping_add(y)
    };
    format!("{:016x}{:016x}", next(), next())
}