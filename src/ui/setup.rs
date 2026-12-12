use super::fonts::semibold_family;
use super::sidebar::{SidebarDrafts, SidebarOutcome};
use super::theme::{
    default_engine_rgb, file_dialog_in, pasteable_singleline, UiPalette, ENGINE_COLOR_PALETTE,
};
use super::widgets::{capsule_toggle_labeled, recessed_subcard};
use crate::config::{self, scan_gguf_models, GgufInfo, RpcFallbackPolicy, StackConfig};
use crate::platform;
use crate::runtime;
use eframe::egui;
use rfd::FileDialog;
use std::collections::HashMap;

fn setup_section_title(ui: &mut egui::Ui, pal: UiPalette, title: &str, subtitle: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .size(12.5)
                .family(semibold_family())
                .color(pal.text),
        )
        .selectable(false),
    );
    if !subtitle.is_empty() {
        ui.add(
            egui::Label::new(egui::RichText::new(subtitle).size(10.5).color(pal.muted))
                .selectable(false),
        );
    }
    ui.add_space(6.0);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_paths_setup(
    ui: &mut egui::Ui,
    pal: UiPalette,
    cfg: &mut StackConfig,
    scanned_models: &mut Vec<String>,
    scanned_mmproj: &mut Vec<String>,
    scanned_mtp: &mut Vec<String>,
    gguf_cache: &mut HashMap<String, GgufInfo>,
    outcome: &mut SidebarOutcome,
) {
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        setup_section_title(
            ui,
            pal,
            "Router, Engines & Model Folders",
            "Global binary locations, GGUF scan directories, and optional mmproj / MTP paths.",
        );
                ui.label("llama-swap (Router):");
                ui.horizontal(|ui| {
                    pasteable_singleline(ui, &mut cfg.llama_swap_exe, 185.0, "");
                    if ui.button("...").clicked() {
                        let mut dlg = FileDialog::new();
                        if cfg!(windows) {
                            dlg = dlg.add_filter("Executable", &["exe"]);
                        }
                        if let Some(p) = dlg.pick_file() {
                            cfg.llama_swap_exe = p.to_string_lossy().to_string();
                            outcome.save_note = Some("Updated llama-swap path.".to_string());
                        }
                    }
                });

                ui.label("Global Engines Folder:");
                ui.horizontal(|ui| {
                    pasteable_singleline(ui, &mut cfg.llama_dir, 185.0, "");
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder() {
                            cfg.llama_dir = p.to_string_lossy().to_string();
                            outcome.save_note = Some("Updated Global Engines folder.".to_string());
                        }
                });


        if cfg!(feature = "plus") {
                    ui.label("External help.md:");
                    ui.horizontal(|ui| {
                        pasteable_singleline(ui, &mut cfg.help_md_path, 185.0, "");
                        if ui.button("...").clicked()
                            && let Some(p) = FileDialog::new()
                                .add_filter("Markdown", &["md", "txt"])
                                .pick_file()
                            {
                                cfg.help_md_path = p.to_string_lossy().to_string();
                                outcome.reload_help = true;
                                outcome.save_note = Some("Updated external help.md path.".to_string());
                            }
                    });

        }
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
                ui.label("Models Folder (.gguf):");
                ui.horizontal(|ui| {
                    if pasteable_singleline(ui, &mut cfg.models_dir, 185.0, "").lost_focus() {
                        *scanned_models = scan_gguf_models(&cfg.models_dir);
                        if cfg.mmproj_dir.trim().is_empty() {
                            *scanned_mmproj = scan_gguf_models(cfg.effective_mmproj_dir());
                        }
                        if cfg.mtp_dir.trim().is_empty() {
                            *scanned_mtp = scan_gguf_models(cfg.effective_mtp_dir());
                        }
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder()
                    {
                        cfg.models_dir = p.to_string_lossy().to_string();
                        *scanned_models = scan_gguf_models(&cfg.models_dir);
                        if cfg.mmproj_dir.trim().is_empty() {
                            *scanned_mmproj = scan_gguf_models(cfg.effective_mmproj_dir());
                        }
                        if cfg.mtp_dir.trim().is_empty() {
                            *scanned_mtp = scan_gguf_models(cfg.effective_mtp_dir());
                        }
                        gguf_cache.clear();
                        outcome.save_note = Some("Updated Models folder.".to_string());
                    }
                });

                ui.label("mmproj Folder (.gguf, optional):");
                ui.horizontal(|ui| {
                    if pasteable_singleline(
                        ui,
                        &mut cfg.mmproj_dir,
                        185.0,
                        "blank = use Models Folder",
                    )
                    .lost_focus()
                    {
                        *scanned_mmproj = scan_gguf_models(cfg.effective_mmproj_dir());
                        outcome.save_note = Some("Updated mmproj folder.".to_string());
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder()
                    {
                        cfg.mmproj_dir = p.to_string_lossy().to_string();
                        *scanned_mmproj = scan_gguf_models(cfg.effective_mmproj_dir());
                        outcome.save_note = Some("Updated mmproj folder.".to_string());
                    }
                });

                ui.label("MTP / Draft Folder (.gguf, optional):");
                ui.horizontal(|ui| {
                    if pasteable_singleline(
                        ui,
                        &mut cfg.mtp_dir,
                        185.0,
                        "blank = use Models Folder",
                    )
                    .lost_focus()
                    {
                        *scanned_mtp = scan_gguf_models(cfg.effective_mtp_dir());
                        outcome.save_note = Some("Updated MTP / Draft folder.".to_string());
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder()
                    {
                        cfg.mtp_dir = p.to_string_lossy().to_string();
                        *scanned_mtp = scan_gguf_models(cfg.effective_mtp_dir());
                        outcome.save_note = Some("Updated MTP / Draft folder.".to_string());
                    }
                });

                ui.label("OpenCode Config (opencode.json, optional):");
                ui.horizontal(|ui| {
                    if pasteable_singleline(
                        ui,
                        &mut cfg.opencode_config_path,
                        185.0,
                        "blank = $OPENCODE_CONFIG",
                    )
                    .on_hover_text(
                        "Leave blank to automatically use $OPENCODE_CONFIG (or ~/.config/opencode/opencode.json).",
                    )
                    .lost_focus()
                    {
                        outcome.save_note = Some("Updated OpenCode config path.".to_string());
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new()
                            .add_filter("OpenCode JSON", &["json", "jsonc"])
                            .pick_file()
                    {
                        cfg.opencode_config_path = p.to_string_lossy().to_string();
                        outcome.save_note = Some("Updated OpenCode config path.".to_string());
                    }
                });
                ui.separator();
                ui.label(
                    egui::RichText::new("FRONTEND (CHAT UI)")
                        .size(10.5)
                        .strong()
                        .color(pal.edit_hl),
                );
                let mut fe_dirty = false;
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    if pasteable_singleline(ui, &mut cfg.frontend_name, 145.0, "e.g. Open WebUI, SillyTavern").lost_focus() {
                        fe_dirty = true;
                    }
                });
                ui.label("Frontend Executable:");
                ui.horizontal(|ui| {
                    if pasteable_singleline(ui, &mut cfg.frontend_exe, 185.0, "open-webui / script...").lost_focus() {
                        fe_dirty = true;
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_file() {
                            cfg.frontend_exe = p.to_string_lossy().to_string();
                            fe_dirty = true;
                        }
                });
                ui.label("Frontend Folder (optional):");
                ui.horizontal(|ui| {
                    if pasteable_singleline(ui, &mut cfg.owu_scripts_dir, 185.0, "Fallback dir (e.g. Scripts/)").lost_focus() {
                        fe_dirty = true;
                    }
                    if ui.button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder() {
                            cfg.owu_scripts_dir = p.to_string_lossy().to_string();
                            fe_dirty = true;
                        }
                });
                ui.horizontal(|ui| {
                    ui.label("Args:");
                    if pasteable_singleline(ui, &mut cfg.frontend_args, 175.0, "serve --port {port}").lost_focus() {
                        fe_dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("URL: ");
                    if pasteable_singleline(ui, &mut cfg.frontend_url, 175.0, "http://127.0.0.1:{port}").lost_focus() {
                        fe_dirty = true;
                    }
                });
                if fe_dirty {
                    outcome.sync_exes = true;
                    outcome.save_note = Some("Updated Frontend settings.".to_string());
                }
    });

    ui.add_space(10.0);

    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        setup_section_title(
            ui,
            pal,
            "Ports, Console Mode & System Tray",
            "Server listening ports and window behavior.",
        );
                ui.horizontal_wrapped(|ui| {
                    ui.label("API:");
                    ui.add(egui::DragValue::new(&mut cfg.server_port).range(1024..=65535));
                    ui.label("Frontend:");
                    ui.add(egui::DragValue::new(&mut cfg.owu_port).range(1024..=65535));
                    if cfg!(feature = "plus") {
                        super::widgets::capsule_toggle_labeled(
                            ui,
                            pal,
                            &mut cfg.enable_mcpo_toggle,
                            "mcpo",
                        );
                    }
                });
                if super::widgets::capsule_toggle_labeled(
                    ui,
                    pal,
                    &mut cfg.use_external_cmd_windows,
                    "Use External CMD",
                )
                .changed()
                {
                    outcome.save_note = Some("Saved console mode preference.".to_string());
                }
                #[cfg(windows)]
                if super::widgets::capsule_toggle_labeled(
                    ui,
                    pal,
                    &mut cfg.minimize_to_tray,
                    "Close to System Tray",
                )
                .on_hover_text("Closing the window hides AI Control Center to the Windows notification area instead of exiting.")
                .changed()
                {
                    outcome.save_note = Some("Saved system tray preference.".to_string());
                }
    });

    if cfg!(feature = "plus") {
        ui.add_space(10.0);
        recessed_subcard(ui, pal, |ui| {
            ui.set_min_width(ui.available_width());
            setup_section_title(
                ui,
                pal,
                "Companion Services & Quick-Action Scripts",
                "Optional header service toggles (e.g. SearXNG) and Tools menu scripts.",
            );
                    egui::CollapsingHeader::new(
                        egui::RichText::new("Companion Services")
                            .size(10.5)
                            .strong()
                            .color(pal.edit_hl),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        let mut del_svc: Option<usize> = None;
                        let mut svc_dirty = false;
                        for (si, svc) in cfg.companion_services.iter_mut().enumerate() {
                            egui::Frame::new()
                                .fill(pal.item_bg)
                                .stroke(egui::Stroke::new(1.0, pal.item_border))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if super::widgets::capsule_toggle(ui, pal, &mut svc.enabled)
                                            .on_hover_text("Show toggle pill in header")
                                            .changed()
                                        {
                                            svc_dirty = true;
                                        }
                                        if pasteable_singleline(ui, &mut svc.name, 105.0, "Name (e.g. SearXNG)").lost_focus() {
                                            svc_dirty = true;
                                        }
                                        ui.label("Port:");
                                        if ui.add(egui::DragValue::new(&mut svc.check_port).speed(1.0)).changed() {
                                            svc_dirty = true;
                                        }
                                        if super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Close,
                                            true,
                                            "Remove service",
                                        )
                                        .clicked()
                                        {
                                            del_svc = Some(si);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Start:");
                                        if pasteable_singleline(ui, &mut svc.start_cmd, 150.0, "start script...").lost_focus() {
                                            svc_dirty = true;
                                        }
                                        if ui.small_button("...").clicked()
                                            && let Some(p) = FileDialog::new().pick_file() {
                                                svc.start_cmd = p.to_string_lossy().to_string();
                                                svc_dirty = true;
                                            }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Stop: ");
                                        if pasteable_singleline(ui, &mut svc.stop_cmd, 150.0, "stop script...").lost_focus() {
                                            svc_dirty = true;
                                        }
                                        if ui.small_button("...").clicked()
                                            && let Some(p) = FileDialog::new().pick_file() {
                                                svc.stop_cmd = p.to_string_lossy().to_string();
                                                svc_dirty = true;
                                            }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Proc: ");
                                        if pasteable_singleline(
                                            ui,
                                            &mut svc.check_process,
                                            150.0,
                                            "optional (e.g. hermes.exe)",
                                        )
                                        .on_hover_text(
                                            "Optional executable name for ON/OFF status when no local TCP port is exposed (set Port to 0).",
                                        )
                                        .lost_focus()
                                        {
                                            svc_dirty = true;
                                        }
                                    });
                                });
                            ui.add_space(3.0);
                        }
                        if let Some(i) = del_svc {
                            cfg.companion_services.remove(i);
                            svc_dirty = true;
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button("+ Add Service").clicked() {
                                cfg.companion_services.push(config::CompanionService {
                                    name: "New Service".to_string(),
                                    start_cmd: String::new(),
                                    stop_cmd: String::new(),
                                    check_port: 8888,
                                    check_process: String::new(),
                                    url: String::new(),
                                    enabled: true,
                                });
                                svc_dirty = true;
                            }
                            if ui.small_button("Save").clicked() {
                                svc_dirty = true;
                            }
                        });
                        if svc_dirty {
                            outcome.sync_exes = true;
                            outcome.save_note = Some("Updated Companion Services.".to_string());
                        }
                    });
                    egui::CollapsingHeader::new(
                        egui::RichText::new("Quick-Action Scripts")
                            .size(10.5)
                            .strong()
                            .color(pal.edit_hl),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        let mut del_sc: Option<usize> = None;
                        let mut sc_dirty = false;
                        for (qi, sc) in cfg.quick_scripts.iter_mut().enumerate() {
                            egui::Frame::new()
                                .fill(pal.item_bg)
                                .stroke(egui::Stroke::new(1.0, pal.item_border))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if pasteable_singleline(ui, &mut sc.label, 170.0, "Button label...").lost_focus() {
                                            sc_dirty = true;
                                        }
                                        if super::widgets::mini_icon_button(
                                            ui,
                                            pal,
                                            super::widgets::MiniIcon::Close,
                                            true,
                                            "Remove script",
                                        )
                                        .clicked()
                                        {
                                            del_sc = Some(qi);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if pasteable_singleline(ui, &mut sc.path, 165.0, "script path...").lost_focus() {
                                            sc_dirty = true;
                                        }
                                        if ui.small_button("...").clicked()
                                            && let Some(p) = FileDialog::new().pick_file() {
                                                sc.path = p.to_string_lossy().to_string();
                                                sc_dirty = true;
                                            }
                                    });
                                });
                            ui.add_space(3.0);
                        }
                        if let Some(i) = del_sc {
                            cfg.quick_scripts.remove(i);
                            sc_dirty = true;
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button("+ Add Script").clicked() {
                                cfg.quick_scripts.push(config::QuickScript {
                                    label: "Run Script".to_string(),
                                    path: String::new(),
                                });
                                sc_dirty = true;
                            }
                            if ui.small_button("Save").clicked() {
                                sc_dirty = true;
                            }
                        });
                        if sc_dirty {
                            outcome.save_note = Some("Updated Quick-Action Scripts.".to_string());
                        }
                    });
        });
    }
}

pub(crate) fn render_engines_setup(
    ui: &mut egui::Ui,
    pal: UiPalette,
    cfg: &mut StackConfig,
    drafts: &mut SidebarDrafts,
    outcome: &mut SidebarOutcome,
) {
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        setup_section_title(
            ui,
            pal,
            "Live Engine Schema Store (engine_schemas.toml)",
            "All 7 engine schemas and dropdown values load live from engine_schemas.toml without recompiling.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Edit engine_schemas.toml")
                .on_hover_text("Open engine_schemas.toml in your default text editor.")
                .clicked()
            {
                config::open_engine_schemas_in_editor();
                outcome.save_note = Some("Opened engine_schemas.toml in editor.".to_string());
            }
            if ui
                .button("Reload Schemas")
                .on_hover_text("Hot-reload engine_schemas.toml into Simple Mode & CLI builders.")
                .clicked()
            {
                config::reload_default_engine_schemas();
                outcome.save_note = Some(config::last_engine_schemas_status());
            }
            if ui
                .button("Reset Defaults")
                .on_hover_text("Backup current file to engine_schemas.toml.bak and restore built-in defaults.")
                .clicked()
            {
                config::reset_default_engine_schemas();
                outcome.save_note = Some(config::last_engine_schemas_status());
            }
        });
        let st = config::last_engine_schemas_status();
        if !st.trim().is_empty() {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(st)
                        .size(10.5)
                        .monospace()
                        .color(pal.muted),
                )
                .selectable(false),
            );
        }
    });

    ui.add_space(10.0);

    recessed_subcard(ui, pal, |ui| {
        let card_w = ui.available_width().max(480.0);
        ui.set_min_width(card_w);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                setup_section_title(
                    ui,
                    pal,
                    "Engine Families & Versions",
                    "Group builds by family (llama.cpp, ik_llama, PolyStrata, RustingStrata, Strata, Basalt, Maya) and check binary versions/flags.",
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Check All Versions")
                    .on_hover_text("Re-probe every configured engine binary in background to refresh versions & supported CLI flags.")
                    .clicked()
                {
                    crate::runtime::clear_disk_version_cache();
                    let bg_ctx = ui.ctx().clone();
                    let notify: crate::runtime::UiNotifier = std::sync::Arc::new(move |_| {
                        bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                    });
                    let mut n = 0usize;
                    for fam in &cfg.engine_families {
                        for ver in &fam.versions {
                            crate::runtime::trigger_engine_probe_async(
                                fam.id.clone(),
                                ver.id.clone(),
                                ver.dir_path.clone(),
                                ver.exe_name.clone(),
                                std::sync::Arc::clone(&notify),
                            );
                            n += 1;
                        }
                    }
                    outcome.save_note = Some(format!("Checking versions for {n} engine build(s)..."));
                }
            });
        });

        // Drain completed background --help / --version probes
        for res in crate::runtime::drain_engine_probe_outcomes() {
            if let Some(err) = res.error {
                outcome.save_note = Some(format!("Probe failed: {err}"));
            } else if let Some(ver) = cfg.find_engine_version_mut(&res.family_id, &res.version_id) {
                let flag_n = res.probed_flags.len();
                ver.detected_version = res.detected_version.clone();
                ver.probed_flags = res.probed_flags;
                let ver_tag = if res.detected_version.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", res.detected_version)
                };
                outcome.save_note = Some(format!(
                    "Probed '{}' — {flag_n} CLI flags cached{ver_tag}.",
                    ver.version_label
                ));
            }
        }

        let fallback_dir = cfg.llama_dir.clone();
        let mut families_dirty = false;
        let mut del_fam_idx: Option<usize> = None;

        for (fidx, fam) in cfg.engine_families.iter_mut().enumerate() {
            let fam_inner_w = (card_w - 22.0).max(440.0);
            egui::Frame::new()
                .fill(pal.item_bg)
                .stroke(egui::Stroke::new(1.0, pal.item_border))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(fam_inner_w);

                    // Full-width Family Header Row: Color | Name | Schema | Right-aligned Count + Delete
                    let ver_count = fam.versions.len();
                    ui.horizontal(|ui| {
                        let mut rgb = fam.color_rgb.unwrap_or_else(|| default_engine_rgb(&fam.name));
                        if ui
                            .color_edit_button_srgb(&mut rgb)
                            .on_hover_text("Family badge color")
                            .changed()
                        {
                            fam.color_rgb = Some(rgb);
                            families_dirty = true;
                            outcome.save_note = Some(format!("Updated color for '{}'.", fam.name));
                        }
                        ui.label(egui::RichText::new("Family:").size(11.0).color(pal.muted));
                        if pasteable_singleline(ui, &mut fam.name, 200.0, "Family name...").lost_focus() {
                            families_dirty = true;
                        }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Schema:").size(11.0).color(pal.muted));
                        let cur_schema_lbl = crate::config::schema_display_name(&fam.schema_id);
                        egui::ComboBox::from_id_salt(("eng_fam_schema", fidx))
                            .selected_text(cur_schema_lbl)
                            .width(195.0)
                            .show_ui(ui, |ui| {
                                for (sid, sname) in crate::config::KNOWN_ENGINE_SCHEMAS {
                                    if ui
                                        .selectable_value(&mut fam.schema_id, (*sid).to_string(), *sname)
                                        .clicked()
                                    {
                                        families_dirty = true;
                                        outcome.save_note = Some(format!(
                                            "Set '{}' schema to {}.",
                                            fam.name, sname
                                        ));
                                    }
                                }
                            });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("Delete")
                                .on_hover_text("Delete Engine Family")
                                .clicked()
                            {
                                del_fam_idx = Some(fidx);
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("{ver_count} ver"))
                                        .size(10.5)
                                        .family(semibold_family())
                                        .color(pal.accent),
                                )
                                .selectable(false),
                            );
                        });
                    });

                    ui.add_space(4.0);

                    let fam_id_copy = fam.id.clone();
                    let fam_schema_copy = fam.schema_id.clone();
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!("Versions ({ver_count})"))
                            .size(11.0)
                            .family(semibold_family())
                            .color(pal.muted),
                    )
                    .id_salt(("eng_fam_vers", &fam_id_copy))
                    .default_open(true)
                    .show(ui, |ui| {
                        let ver_inner_w = (fam_inner_w - 28.0).max(400.0);
                        let mut del_ver_idx: Option<usize> = None;

                        for (vidx, ver) in fam.versions.iter_mut().enumerate() {
                            egui::Frame::new()
                                .fill(pal.code_bg)
                                .stroke(egui::Stroke::new(1.0, pal.item_border))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_min_width(ver_inner_w);

                                    // Wide horizontal row: Ver | Exe + .exe | Folder + ... | Probe | X
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new("Ver:").size(10.5).color(pal.muted));
                                        if pasteable_singleline(ui, &mut ver.version_label, 118.0, "Version...")
                                            .lost_focus()
                                        {
                                            families_dirty = true;
                                        }

                                        ui.label(egui::RichText::new("Exe:").size(10.5).color(pal.muted));
                                        if pasteable_singleline(ui, &mut ver.exe_name, 165.0, "exe...").lost_focus() {
                                            families_dirty = true;
                                        }
                                        if ui.small_button(".exe").clicked() {
                                            let start = if ver.dir_path.trim().is_empty() {
                                                fallback_dir.as_str()
                                            } else {
                                                ver.dir_path.as_str()
                                            };
                                            let mut dlg = file_dialog_in(start);
                                            if cfg!(windows) {
                                                dlg = dlg.add_filter("Executable / Script", &["exe", "bat", "cmd"]);
                                            }
                                            if let Some(p) = dlg.pick_file() {
                                                if let Some(par) = p.parent() {
                                                    ver.dir_path = par.to_string_lossy().to_string();
                                                }
                                                if let Some(fname) = p.file_name() {
                                                    ver.exe_name = fname.to_string_lossy().to_string();
                                                }
                                                ver.detected_version.clear();
                                                ver.probed_flags.clear();
                                                crate::runtime::clear_disk_version_cache();
                                                let bg_ctx = ui.ctx().clone();
                                                let notify: crate::runtime::UiNotifier =
                                                    std::sync::Arc::new(move |_| {
                                                        bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                                                    });
                                                crate::runtime::trigger_engine_probe_async(
                                                    fam_id_copy.clone(),
                                                    ver.id.clone(),
                                                    ver.dir_path.clone(),
                                                    ver.exe_name.clone(),
                                                    notify,
                                                );
                                                families_dirty = true;
                                                outcome.save_note = Some(format!(
                                                    "Updated binary for '{}' — checking version...",
                                                    ver.version_label
                                                ));
                                            }
                                        }

                                        ui.label(egui::RichText::new("Folder:").size(10.5).color(pal.muted));
                                        let dir_w = (ver_inner_w - 575.0).clamp(185.0, 460.0);
                                        if pasteable_singleline(ui, &mut ver.dir_path, dir_w, "Folder...").lost_focus() {
                                            families_dirty = true;
                                        }
                                        if ui.small_button("...").clicked() {
                                            let start = if ver.dir_path.trim().is_empty() {
                                                fallback_dir.as_str()
                                            } else {
                                                ver.dir_path.as_str()
                                            };
                                            if let Some(p) = file_dialog_in(start).pick_folder() {
                                                ver.dir_path = p.to_string_lossy().to_string();
                                                ver.detected_version.clear();
                                                ver.probed_flags.clear();
                                                crate::runtime::clear_disk_version_cache();
                                                let bg_ctx = ui.ctx().clone();
                                                let notify: crate::runtime::UiNotifier =
                                                    std::sync::Arc::new(move |_| {
                                                        bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                                                    });
                                                crate::runtime::trigger_engine_probe_async(
                                                    fam_id_copy.clone(),
                                                    ver.id.clone(),
                                                    ver.dir_path.clone(),
                                                    ver.exe_name.clone(),
                                                    notify,
                                                );
                                                families_dirty = true;
                                                outcome.save_note = Some(format!(
                                                    "Updated folder for '{}' — checking version...",
                                                    ver.version_label
                                                ));
                                            }
                                        }

                                        let disp_ver = crate::runtime::resolve_display_engine_version(
                                            &ver.detected_version,
                                            &ver.dir_path,
                                            &ver.exe_name,
                                            "",
                                        );
                                        let bin_exists = if ver.dir_path.trim().is_empty() {
                                            std::path::Path::new(ver.exe_name.trim()).exists()
                                        } else {
                                            std::path::Path::new(ver.dir_path.trim())
                                                .join(ver.exe_name.trim())
                                                .exists()
                                        };
                                        let (v_txt, v_col) = if !bin_exists {
                                            ("Missing".to_string(), egui::Color32::from_rgb(248, 113, 113))
                                        } else if !disp_ver.is_empty() {
                                            (disp_ver, egui::Color32::from_rgb(52, 211, 153))
                                        } else {
                                            ("Unprobed".to_string(), pal.muted)
                                        };
                                        egui::Frame::new()
                                            .fill(pal.well_bg)
                                            .stroke(egui::Stroke::new(1.0, v_col.gamma_multiply(0.55)))
                                            .corner_radius(egui::CornerRadius::same(4))
                                            .inner_margin(egui::Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(v_txt)
                                                        .size(10.0)
                                                        .monospace()
                                                        .color(v_col),
                                                );
                                            });

                                        let probing = crate::runtime::is_engine_probe_in_flight(&ver.id);
                                        let probe_lbl = if probing { "Probing..." } else { "Probe" };
                                        let probe_tip = if ver.probed_flags.is_empty() {
                                            "Run `<exe> --help` & `--version` in background to detect supported flags."
                                                .to_string()
                                        } else {
                                            let sample: Vec<&str> = ver
                                                .probed_flags
                                                .iter()
                                                .take(24)
                                                .map(String::as_str)
                                                .collect();
                                            let ver_line = if ver.detected_version.is_empty() {
                                                String::new()
                                            } else {
                                                format!("Version: {}\n", ver.detected_version)
                                            };
                                            format!(
                                                "{ver_line}{} flags cached:\n{}",
                                                ver.probed_flags.len(),
                                                sample.join("  ")
                                            )
                                        };
                                        if ui
                                            .add_enabled(
                                                !probing,
                                                egui::Button::new(egui::RichText::new(probe_lbl).size(10.5)),
                                            )
                                            .on_hover_text(probe_tip)
                                            .clicked()
                                        {
                                            let bg_ctx = ui.ctx().clone();
                                            let notify: crate::runtime::UiNotifier =
                                                std::sync::Arc::new(move |_| {
                                                    bg_ctx.request_repaint_of(egui::ViewportId::ROOT);
                                                });
                                            crate::runtime::trigger_engine_probe_async(
                                                fam_id_copy.clone(),
                                                ver.id.clone(),
                                                ver.dir_path.clone(),
                                                ver.exe_name.clone(),
                                                notify,
                                            );
                                        }
                                        if ver_count > 1
                                            && super::widgets::mini_icon_button(
                                                ui,
                                                pal,
                                                super::widgets::MiniIcon::Close,
                                                true,
                                                "Remove version",
                                            )
                                            .clicked()
                                        {
                                            del_ver_idx = Some(vidx);
                                        }
                                    });

                                    if !crate::config::schema_is_llama_cpp(&fam_schema_copy) {
                                        ui.add_space(3.0);
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("Args:").size(10.5).color(pal.muted));
                                            let ph = crate::config::default_args_for_schema(&fam_schema_copy);
                                            let args_w = (ver_inner_w - 64.0).max(200.0);
                                            if pasteable_singleline(ui, &mut ver.default_args, args_w, ph)
                                                .lost_focus()
                                            {
                                                families_dirty = true;
                                            }
                                        });
                                    }

                                    if !ver.probed_flags.is_empty() || !ver.detected_version.is_empty() {
                                        ui.add_space(2.0);
                                        let meta = if ver.detected_version.is_empty() {
                                            format!("{} flags cached", ver.probed_flags.len())
                                        } else {
                                            format!(
                                                "{} flags cached  |  {}",
                                                ver.probed_flags.len(),
                                                ver.detected_version
                                            )
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(meta)
                                                    .size(10.0)
                                                    .monospace()
                                                    .color(egui::Color32::from_rgb(52, 211, 153)),
                                            )
                                            .selectable(false),
                                        );
                                    }
                                });
                            ui.add_space(4.0);
                        }

                        if let Some(dvi) = del_ver_idx {
                            let removed = fam.versions.remove(dvi);
                            families_dirty = true;
                            outcome.save_note = Some(format!(
                                "Removed version '{}' from '{}'.",
                                removed.version_label, fam.name
                            ));
                        }

                        // Quick + Add Version inside this family
                        let draft_id = ui.make_persistent_id(("cc_add_ver_lbl", &fam_id_copy));
                        let mut new_ver_lbl: String = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<String>(draft_id).unwrap_or_default());
                        ui.horizontal(|ui| {
                            pasteable_singleline(
                                ui,
                                &mut new_ver_lbl,
                                230.0,
                                "New version label (e.g. b5300)...",
                            );
                            if ui.button("+ Add Version").clicked() && !new_ver_lbl.trim().is_empty() {
                                let vlbl = new_ver_lbl.trim().to_string();
                                let mut vid = crate::config::slugify(&format!("{fam_id_copy}-{vlbl}"));
                                let base = vid.clone();
                                let mut n = 2usize;
                                while fam.versions.iter().any(|v| v.id == vid) {
                                    vid = format!("{base}-{n}");
                                    n += 1;
                                }
                                let template = fam.versions.last().cloned();
                                fam.versions.push(crate::config::EngineVersion {
                                    id: vid,
                                    version_label: vlbl.clone(),
                                    dir_path: template
                                        .as_ref()
                                        .map(|t| t.dir_path.clone())
                                        .unwrap_or_default(),
                                    exe_name: template
                                        .as_ref()
                                        .map(|t| t.exe_name.clone())
                                        .unwrap_or_else(|| {
                                            crate::config::default_exe_for_schema(&fam_schema_copy)
                                        }),
                                    default_args: template
                                        .as_ref()
                                        .map(|t| t.default_args.clone())
                                        .unwrap_or_else(|| {
                                            crate::config::default_args_for_schema(&fam_schema_copy)
                                                .to_string()
                                        }),
                                    color_rgb_override: None,
                                    env_vars: std::collections::BTreeMap::new(),
                                    detected_version: String::new(),
                                    probed_flags: Vec::new(),
                                });
                                new_ver_lbl.clear();
                                families_dirty = true;
                                outcome.save_note =
                                    Some(format!("Added version '{vlbl}' to '{}'.", fam.name));
                            }
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(draft_id, new_ver_lbl));
                    });
                });
            ui.add_space(8.0);
        }

        if let Some(dfi) = del_fam_idx {
            let removed = cfg.engine_families.remove(dfi);
            families_dirty = true;
            outcome.save_note = Some(format!("Removed engine family '{}'.", removed.name));
        }

        // Full-width "Add New Engine Family" card
        let add_inner_w = (card_w - 22.0).max(440.0);
        egui::Frame::new()
            .fill(pal.item_bg)
            .stroke(egui::Stroke::new(1.0, pal.item_border))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(add_inner_w);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("Add New Engine Family")
                            .size(11.5)
                            .family(semibold_family())
                            .color(pal.text),
                    )
                    .selectable(false),
                );
                ui.add_space(4.0);
                if drafts.new_engine_kind == "custom" || drafts.new_engine_kind.trim().is_empty() {
                    drafts.new_engine_kind = "llama_cpp".to_string();
                }

                ui.horizontal_wrapped(|ui| {
                    ui.color_edit_button_srgb(&mut drafts.new_engine_color)
                        .on_hover_text("Pick color for this engine family");
                    pasteable_singleline(
                        ui,
                        &mut drafts.new_engine_label,
                        200.0,
                        "Family name (e.g. PolyStrata)...",
                    );
                    let cur_new_schema = crate::config::schema_display_name(&drafts.new_engine_kind);
                    egui::ComboBox::from_id_salt("new_eng_schema")
                        .selected_text(cur_new_schema)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for (sid, sname) in crate::config::KNOWN_ENGINE_SCHEMAS {
                                if ui
                                    .selectable_value(
                                        &mut drafts.new_engine_kind,
                                        (*sid).to_string(),
                                        *sname,
                                    )
                                    .clicked()
                                {
                                    drafts.new_engine_exe = crate::config::default_exe_for_schema(sid);
                                    drafts.new_engine_args =
                                        crate::config::default_args_for_schema(sid).to_string();
                                }
                            }
                        });
                    ui.label(egui::RichText::new("Exe:").size(10.5).color(pal.muted));
                    pasteable_singleline(ui, &mut drafts.new_engine_exe, 170.0, "exe...");
                    if ui.small_button(".exe").clicked() {
                        let mut dlg = FileDialog::new();
                        if cfg!(windows) {
                            dlg = dlg.add_filter("Executable / Script", &["exe", "bat", "cmd"]);
                        }
                        if let Some(p) = dlg.pick_file() {
                            if let Some(par) = p.parent() {
                                drafts.new_engine_dir = par.to_string_lossy().to_string();
                            }
                            if let Some(fname) = p.file_name() {
                                drafts.new_engine_exe = fname.to_string_lossy().to_string();
                            }
                            if drafts.new_engine_label.trim().is_empty()
                                && let Some(stem) = p.file_stem()
                            {
                                drafts.new_engine_label = stem.to_string_lossy().to_string();
                            }
                            let inferred = config::infer_schema_id(
                                &drafts.new_engine_label,
                                "custom",
                                &drafts.new_engine_exe,
                            );
                            if inferred != "generic_custom" {
                                drafts.new_engine_kind = inferred.clone();
                                drafts.new_engine_args =
                                    config::default_args_for_schema(&inferred).to_string();
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Folder:").size(10.5).color(pal.muted));
                    let new_dir_w = (add_inner_w - 300.0).clamp(220.0, 480.0);
                    pasteable_singleline(ui, &mut drafts.new_engine_dir, new_dir_w, "Engine folder...");
                    if ui.small_button("...").clicked()
                        && let Some(p) = FileDialog::new().pick_folder()
                    {
                        drafts.new_engine_dir = p.to_string_lossy().to_string();
                    }
                    if !crate::config::schema_is_llama_cpp(&drafts.new_engine_kind) {
                        ui.label(egui::RichText::new("Args:").size(10.5).color(pal.muted));
                        let ph = crate::config::default_args_for_schema(&drafts.new_engine_kind);
                        pasteable_singleline(ui, &mut drafts.new_engine_args, 220.0, ph);
                    }
                    if ui.button("+ Add Family").clicked()
                        && !drafts.new_engine_label.trim().is_empty()
                        && !drafts.new_engine_dir.trim().is_empty()
                    {
                        let lbl = drafts.new_engine_label.trim().to_string();
                        let schema_id = drafts.new_engine_kind.clone();
                        let exe_n = if drafts.new_engine_exe.trim().is_empty() {
                            crate::config::default_exe_for_schema(&schema_id)
                        } else {
                            drafts.new_engine_exe.trim().to_string()
                        };
                        let def_args = if crate::config::schema_is_llama_cpp(&schema_id) {
                            String::new()
                        } else {
                            drafts.new_engine_args.trim().to_string()
                        };
                        let mut fam_id = crate::config::slugify(&lbl);
                        if fam_id.is_empty() {
                            fam_id = format!("engine-{}", cfg.engine_families.len() + 1);
                        }
                        let base = fam_id.clone();
                        let mut n = 2usize;
                        while cfg.engine_families.iter().any(|f| f.id == fam_id) {
                            fam_id = format!("{base}-{n}");
                            n += 1;
                        }
                        let ver_id = format!("{fam_id}-v1");
                        cfg.engine_families.push(crate::config::EngineFamily {
                            id: fam_id,
                            name: lbl.clone(),
                            schema_id,
                            color_rgb: Some(drafts.new_engine_color),
                            default_env: std::collections::BTreeMap::new(),
                            versions: vec![crate::config::EngineVersion {
                                id: ver_id,
                                version_label: "Default".to_string(),
                                dir_path: drafts.new_engine_dir.trim().to_string(),
                                exe_name: exe_n,
                                default_args: def_args,
                                color_rgb_override: None,
                                env_vars: std::collections::BTreeMap::new(),
                                detected_version: String::new(),
                                probed_flags: Vec::new(),
                            }],
                        });
                        families_dirty = true;
                        let next_idx = cfg.engine_families.len() % ENGINE_COLOR_PALETTE.len();
                        drafts.new_engine_color = ENGINE_COLOR_PALETTE[next_idx];
                        drafts.new_engine_label.clear();
                        drafts.new_engine_dir.clear();
                        drafts.new_engine_args.clear();
                        drafts.new_engine_kind = "llama_cpp".to_string();
                        drafts.new_engine_exe = platform::default_exe_name("llama-server");
                        outcome.save_note = Some(format!("Added engine family '{lbl}'."));
                    }
                });
            });

        if families_dirty {
            cfg.sync_saved_engines_from_families();
        }
    });
}
pub(crate) fn render_lan_nodes_setup(
    ui: &mut egui::Ui,
    pal: UiPalette,
    cfg: &mut StackConfig,
    drafts: &mut SidebarDrafts,
    outcome: &mut SidebarOutcome,
) {
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        setup_section_title(
            ui,
            pal,
            "Secondary Node (LAN / RPC & Multi-Machine Control)",
            "Configure your centralized LAN GPU worker, fallback policy, and Plus Primary/Secondary orchestration.",
        );
                    let mut sn_dirty = false;
                    if capsule_toggle_labeled(
                        ui,
                        pal,
                        &mut cfg.secondary_node.enabled,
                        "Enable Secondary Node",
                    )
                    .on_hover_text("Centralized LAN GPU node used by all RPC-enabled profiles (and llama-swap peers).")
                    .changed()
                    {
                        sn_dirty = true;
                        drafts.rpc_test_status = None;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Label:");
                        if pasteable_singleline(ui, &mut cfg.secondary_node.label, 165.0, "Secondary Node").lost_focus() {
                            sn_dirty = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Host/IP:");
                        if pasteable_singleline(ui, &mut cfg.secondary_node.host, 155.0, "10.0.0.20").lost_focus() {
                            sn_dirty = true;
                            drafts.rpc_test_status = None;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("RPC Port:");
                        if ui.add(egui::DragValue::new(&mut cfg.secondary_node.rpc_port).range(1..=65535)).changed() {
                            sn_dirty = true;
                            drafts.rpc_test_status = None;
                        }
                        ui.label("Peer Port:").on_hover_text("HTTP port on the secondary node for llama-swap peer routing.");
                        if ui.add(egui::DragValue::new(&mut cfg.secondary_node.peer_port).range(1..=65535)).changed() {
                            sn_dirty = true;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("RPC Policy:")
                            .on_hover_text("Auto probes TCP (120ms) at launch and falls back locally if the node is off. Strict always passes --rpc.");
                        let prev_pol = cfg.secondary_node.rpc_fallback;
                        egui::ComboBox::from_id_salt("cc_setup_rpc_policy")
                            .width(155.0)
                            .selected_text(cfg.secondary_node.rpc_fallback.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut cfg.secondary_node.rpc_fallback,
                                    RpcFallbackPolicy::Auto,
                                    RpcFallbackPolicy::Auto.label(),
                                );
                                ui.selectable_value(
                                    &mut cfg.secondary_node.rpc_fallback,
                                    RpcFallbackPolicy::Strict,
                                    RpcFallbackPolicy::Strict.label(),
                                );
                            });
                        if cfg.secondary_node.rpc_fallback != prev_pol {
                            sn_dirty = true;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        let host_t = cfg.secondary_node.host.trim();
                        let can_test = !host_t.is_empty() && cfg.secondary_node.rpc_port > 0;
                        if ui
                            .add_enabled(can_test, egui::Button::new("Test RPC"))
                            .on_hover_text("Quick 350ms TCP connect test against Host:RPC Port")
                            .clicked()
                        {
                            let ep = format!("{}:{}", host_t, cfg.secondary_node.rpc_port);
                            let ok = runtime::probe_tcp_endpoint(&ep, 350);
                            drafts.rpc_test_status = Some(if ok {
                                (true, format!("RPC Online ({ep})"))
                            } else {
                                (
                                    false,
                                    format!("RPC Offline ({ep}) — check ggml-rpc-server & firewall"),
                                )
                            });
                        }
                        if let Some((ok, msg)) = &drafts.rpc_test_status {
                            let col = if *ok {
                                egui::Color32::from_rgb(52, 211, 153)
                            } else {
                                egui::Color32::from_rgb(248, 113, 113)
                            };
                            ui.label(egui::RichText::new(msg).size(11.0).strong().color(col));
                        }
                    });
                    #[cfg(feature = "plus")]
                    {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.label(
                            egui::RichText::new("LAN Orchestration (Plus)")
                                .size(11.0)
                                .strong()
                                .color(pal.accent),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Node Role:")
                                .on_hover_text("Standalone: single PC. Primary: controls a Secondary LAN node. Secondary: passive authenticated worker controlled by Primary.");
                            let prev_role = cfg.secondary_node.role;
                            egui::ComboBox::from_id_salt("cc_setup_node_role")
                                .width(180.0)
                                .selected_text(cfg.secondary_node.role.label())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut cfg.secondary_node.role,
                                        crate::config::NodeRole::Standalone,
                                        crate::config::NodeRole::Standalone.label(),
                                    );
                                    ui.selectable_value(
                                        &mut cfg.secondary_node.role,
                                        crate::config::NodeRole::Primary,
                                        crate::config::NodeRole::Primary.label(),
                                    );
                                    ui.selectable_value(
                                        &mut cfg.secondary_node.role,
                                        crate::config::NodeRole::Secondary,
                                        crate::config::NodeRole::Secondary.label(),
                                    );
                                });
                            if cfg.secondary_node.role != prev_role {
                                sn_dirty = true;
                                drafts.rpc_test_status = None;
                            }
                        });

                        if cfg.secondary_node.role != crate::config::NodeRole::Standalone {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Control Port:")
                                    .on_hover_text("Authenticated LAN HTTP control port shared between Primary and Secondary (default 11450).");
                                if ui
                                    .add(egui::DragValue::new(&mut cfg.secondary_node.control_port).range(1024..=65535))
                                    .changed()
                                {
                                    sn_dirty = true;
                                }
                                if cfg.secondary_node.role == crate::config::NodeRole::Secondary {
                                    ui.label("Bind IP:");
                                    if pasteable_singleline(ui, &mut cfg.secondary_node.bind_ip, 95.0, "0.0.0.0").lost_focus() {
                                        sn_dirty = true;
                                    }
                                }
                            });

                            ui.horizontal_wrapped(|ui| {
                                ui.label("Auth Token:");
                                if pasteable_singleline(ui, &mut cfg.secondary_node.node_auth_token, 150.0, "Shared Bearer secret").lost_focus() {
                                    sn_dirty = true;
                                }
                                if ui
                                    .small_button("Generate")
                                    .on_hover_text("Generate a fresh 32-char hex shared secret")
                                    .clicked()
                                {
                                    cfg.secondary_node.node_auth_token = runtime::generate_node_auth_token();
                                    sn_dirty = true;
                                }
                                if ui
                                    .add_enabled(!cfg.secondary_node.node_auth_token.trim().is_empty(), egui::Button::new("Copy").small())
                                    .on_hover_text("Copy Auth Token to clipboard")
                                    .clicked()
                                {
                                    crate::platform::copy_to_clipboard(cfg.secondary_node.node_auth_token.trim());
                                }
                            });
                        }

                        if cfg.secondary_node.role == crate::config::NodeRole::Primary {
                            ui.horizontal_wrapped(|ui| {
                                let host_t = cfg.secondary_node.host.trim();
                                let tok_t = cfg.secondary_node.node_auth_token.trim();
                                let can_ctrl = !host_t.is_empty() && cfg.secondary_node.control_port > 0 && !tok_t.is_empty();
                                if ui
                                    .add_enabled(can_ctrl, egui::Button::new("Test Dual-Port (Ctrl + RPC)"))
                                    .on_hover_text("Probes both Control Port (authenticated GET /status) and RPC Port in one click to separate firewall blocks from offline hosts.")
                                    .clicked()
                                {
                                    let rpc_ep = format!("{}:{}", host_t, cfg.secondary_node.rpc_port);
                                    let rpc_up = cfg.secondary_node.rpc_port > 0
                                        && runtime::probe_tcp_endpoint(&rpc_ep, 350);
                                    match runtime::fetch_secondary_status(host_t, cfg.secondary_node.control_port, tok_t, 500) {
                                        Ok(st) => {
                                            let mode_lbl = st.mode.label();
                                            let is_rpc_mode = mode_lbl.to_ascii_lowercase().contains("rpc");
                                            let (ok, rpc_diag) = if rpc_up {
                                                (true, format!("RPC :{} Open", cfg.secondary_node.rpc_port))
                                            } else if is_rpc_mode {
                                                (
                                                    false,
                                                    format!(
                                                        "RPC :{} BLOCKED — check Windows Firewall on Secondary",
                                                        cfg.secondary_node.rpc_port
                                                    ),
                                                )
                                            } else {
                                                (
                                                    true,
                                                    format!(
                                                        "RPC :{} Standby (starts on RPC launch)",
                                                        cfg.secondary_node.rpc_port
                                                    ),
                                                )
                                            };
                                            drafts.rpc_test_status = Some((
                                                ok,
                                                format!(
                                                    "Control :{} OK ({}, {}/{} MiB) | {}",
                                                    cfg.secondary_node.control_port,
                                                    mode_lbl,
                                                    st.vram_used_mib,
                                                    st.vram_total_mib,
                                                    rpc_diag
                                                ),
                                            ));
                                        }
                                        Err(e) => {
                                            if rpc_up {
                                                drafts.rpc_test_status = Some((
                                                    false,
                                                    format!(
                                                        "RPC :{} Open | Control :{} Err: {e}",
                                                        cfg.secondary_node.rpc_port,
                                                        cfg.secondary_node.control_port
                                                    ),
                                                ));
                                            } else {
                                                drafts.rpc_test_status = Some((
                                                    false,
                                                    format!(
                                                        "Host unreachable — Control :{} ({e}) & RPC :{} both closed",
                                                        cfg.secondary_node.control_port,
                                                        cfg.secondary_node.rpc_port
                                                    ),
                                                ));
                                            }
                                        }
                                    }
                                }
                            });
                        }

                        if cfg.secondary_node.role == crate::config::NodeRole::Secondary {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("llama.cpp RPC Exe:");
                                if pasteable_singleline(ui, &mut cfg.secondary_node.rpc_server_exe, 170.0, "ggml-rpc-server.exe").lost_focus() {
                                    sn_dirty = true;
                                }
                                if ui.small_button("Pick").clicked() {
                                    let base = std::path::Path::new(&cfg.secondary_node.rpc_server_exe)
                                        .parent()
                                        .and_then(|p| p.to_str())
                                        .unwrap_or(&cfg.llama_dir);
                                    let mut dlg = file_dialog_in(base);
                                    if cfg!(windows) {
                                        dlg = dlg.add_filter("Executable", &["exe"]);
                                    }
                                    if let Some(p) = dlg.pick_file() {
                                        cfg.secondary_node.rpc_server_exe = p.to_string_lossy().to_string();
                                        sn_dirty = true;
                                    }
                                }
                            });

                            ui.horizontal_wrapped(|ui| {
                                ui.label("ik_llama RPC Exe:");
                                if pasteable_singleline(ui, &mut cfg.secondary_node.ik_rpc_server_exe, 170.0, "rpc-server.exe (ik_llama)").lost_focus() {
                                    sn_dirty = true;
                                }
                                if ui.small_button("Pick").clicked() {
                                    let base = std::path::Path::new(&cfg.secondary_node.ik_rpc_server_exe)
                                        .parent()
                                        .and_then(|p| p.to_str())
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or(&cfg.llama_dir);
                                    let mut dlg = file_dialog_in(base);
                                    if cfg!(windows) {
                                        dlg = dlg.add_filter("Executable", &["exe"]);
                                    }
                                    if let Some(p) = dlg.pick_file() {
                                        cfg.secondary_node.ik_rpc_server_exe = p.to_string_lossy().to_string();
                                        sn_dirty = true;
                                    }
                                }
                            });

                            ui.horizontal_wrapped(|ui| {
                                ui.label("Default RPC Backend:");
                                let mut b_idx: u8 = match cfg.secondary_node.active_rpc_backend {
                                    crate::config::RpcBackendKind::LlamaCpp => 0,
                                    crate::config::RpcBackendKind::IkLlama => 1,
                                };
                                if crate::ui::widgets::segmented_toggle(
                                    ui,
                                    pal,
                                    &mut b_idx,
                                    &[(0u8, "llama.cpp"), (1u8, "ik_llama.cpp")],
                                ) {
                                    cfg.secondary_node.active_rpc_backend = if b_idx == 1 {
                                        crate::config::RpcBackendKind::IkLlama
                                    } else {
                                        crate::config::RpcBackendKind::LlamaCpp
                                    };
                                    sn_dirty = true;
                                }
                            });

                            ui.horizontal_wrapped(|ui| {
                                if capsule_toggle_labeled(
                                    ui,
                                    pal,
                                    &mut cfg.secondary_node.rpc_enable_cache,
                                    "RPC Cache (-c)",
                                )
                                .on_hover_text("Passes -c to ggml-rpc-server to cache tensors across runs")
                                .changed()
                                {
                                    sn_dirty = true;
                                }
                                ui.label("Allow Primary IP:");
                                if pasteable_singleline(ui, &mut cfg.secondary_node.allowed_primary_ip, 105.0, "Optional allowlist").lost_focus() {
                                    sn_dirty = true;
                                }
                            });

                            if capsule_toggle_labeled(
                                ui,
                                pal,
                                &mut cfg.secondary_node.pre_rpc_cleanup_enabled,
                                "Pre-RPC VRAM Cleanup",
                            )
                            .on_hover_text("Before entering RPC mode, gracefully close only the configured GPU-holding process names below.")
                            .changed()
                            {
                                sn_dirty = true;
                            }
                            if cfg.secondary_node.pre_rpc_cleanup_enabled {
                                let draft_id = ui.make_persistent_id("cc_setup_pre_rpc_proc_draft");
                                let mut proc_draft = ui.ctx().data_mut(|d| {
                                    d.get_temp::<String>(draft_id).unwrap_or_default()
                                });
                                ui.horizontal(|ui| {
                                    pasteable_singleline(ui, &mut proc_draft, 140.0, "e.g. obs64.exe");
                                    if ui
                                        .add_enabled(!proc_draft.trim().is_empty(), egui::Button::new("+ Add").small())
                                        .clicked()
                                    {
                                        let entry = proc_draft.trim().to_string();
                                        if !cfg.secondary_node.pre_rpc_close_processes.iter().any(|p| p.eq_ignore_ascii_case(&entry)) {
                                            cfg.secondary_node.pre_rpc_close_processes.push(entry);
                                            sn_dirty = true;
                                        }
                                        proc_draft.clear();
                                    }
                                });
                                ui.ctx().data_mut(|d| d.insert_temp(draft_id, proc_draft));

                                if !cfg.secondary_node.pre_rpc_close_processes.is_empty() {
                                    let mut remove_idx: Option<usize> = None;
                                    ui.horizontal_wrapped(|ui| {
                                        for (i, name) in cfg.secondary_node.pre_rpc_close_processes.iter().enumerate() {
                                            if ui.small_button(format!("{name} x")).clicked() {
                                                remove_idx = Some(i);
                                            }
                                        }
                                    });
                                    if let Some(i) = remove_idx {
                                        cfg.secondary_node.pre_rpc_close_processes.remove(i);
                                        sn_dirty = true;
                                    }
                                }
                            }
                        }
                    }

                    if sn_dirty {
                        outcome.save_note = Some("Updated Secondary Node settings.".to_string());
                    }
    });
}