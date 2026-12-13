//! MODULE: src/ui/views/drawer.rs
//! OWNS: Collapsible right drawer (`Code / YAML` with color-coded live CLI diff + `Help` viewer).
//! DEPENDS_ON: app, config, eframe::egui, plan, platform, ui::kit
//! INVARIANTS: Read-only preview; never mutates `AppConfig` directly.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState, CodePreviewScope, RightDrawerTab};
use crate::config::{RoutingMode, lookup_help};
use crate::plan::{
    DiffKind, PlanRequest, build_engine_plan, build_routing_set_ini, build_routing_set_yaml,
    compute_cli_diff, format_cli_preview,
};
use crate::platform::{copy_to_clipboard, open_text_in_editor};
use crate::ui::kit::{
    MiniIcon, Palette, mini_icon_button, pill_badge, recessed_card_frame, segmented_control,
    strip_button,
};
use eframe::egui::{self, RichText, Ui};

/// Renders the collapsible right drawer (`Code / YAML` or `Help`).
pub fn draw_right_drawer(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    ui.horizontal(|ui| {
        let mut tab = state.drawer_tab;
        if segmented_control(
            ui,
            pal,
            &mut tab,
            &[
                (RightDrawerTab::CodeYaml, "Code / YAML"),
                (RightDrawerTab::Help, "Help"),
            ],
        ) {
            actions.push(AppAction::SetDrawerTab(tab));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if mini_icon_button(ui, pal, MiniIcon::Close, "Close drawer", false).clicked() {
                actions.push(AppAction::ToggleDrawer);
            }
        });
    });
    ui.separator();

    match state.drawer_tab {
        RightDrawerTab::CodeYaml => draw_code_yaml_tab(ui, state, pal, actions),
        RightDrawerTab::Help => draw_help_tab(ui, state, pal, actions),
    }
}

fn draw_code_yaml_tab(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let mut scope = state.code_scope;
    ui.horizontal(|ui| {
        if segmented_control(
            ui,
            pal,
            &mut scope,
            &[
                (CodePreviewScope::ProfileCli, "Profile CLI"),
                (CodePreviewScope::RoutingSet, "Routing Set"),
            ],
        ) {
            actions.push(AppAction::SetCodeScope(scope));
        }
    });
    ui.add_space(6.0);

    match scope {
        CodePreviewScope::ProfileCli => draw_profile_cli_preview(ui, state, pal, actions),
        CodePreviewScope::RoutingSet => draw_routing_set_preview(ui, state, pal, actions),
    }
}

fn draw_profile_cli_preview(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let Some(prof) = state.selected_profile() else {
        ui.label(RichText::new("No profile selected.").color(pal.text_muted));
        return;
    };
    let port_s = prof.port.to_string();
    let cur_plan = match build_engine_plan(&state.cfg, prof, PlanRequest::direct_preview(&port_s)) {
        Ok(p) => p,
        Err(e) => {
            ui.label(RichText::new(e).color(pal.danger));
            return;
        }
    };
    let exe_name = cur_plan
        .exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("engine");
    let raw_cmd = format_cli_preview(exe_name, &cur_plan.args, &cur_plan.envs);

    let saved_plan = state
        .saved_cfg
        .find_profile(&prof.id)
        .and_then(|sp| {
            let sp_port = sp.port.to_string();
            build_engine_plan(&state.saved_cfg, sp, PlanRequest::direct_preview(&sp_port)).ok()
        })
        .unwrap_or_else(|| cur_plan.clone());
    let diff = compute_cli_diff(&cur_plan, &saved_plan);

    ui.horizontal(|ui| {
        if strip_button(ui, pal, "Copy CLI", false).clicked() {
            copy_to_clipboard(&raw_cmd);
            actions.push(AppAction::SetStatus("Copied CLI command to clipboard.".into()));
        }
        if strip_button(ui, pal, "Open in Editor", false).clicked() {
            open_text_in_editor("acc_profile_cli.txt", &raw_cmd);
        }
        if diff.change_count > 0 {
            pill_badge(ui, pal, &format!("{} unsaved diff", diff.change_count), pal.warning);
        }
    });
    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .id_salt("drawer_cli_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            recessed_card_frame(pal).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 3.0);
                    for (env_s, kind) in &diff.env_diffs {
                        let col = diff_color(pal, *kind);
                        ui.label(RichText::new(env_s).monospace().size(11.5).color(col));
                    }
                    ui.label(
                        RichText::new(&diff.exe_name)
                            .monospace()
                            .strong()
                            .size(11.5)
                            .color(pal.accent),
                    );
                    for (tok, kind) in &diff.tokens {
                        let col = diff_color(pal, *kind);
                        ui.label(RichText::new(tok).monospace().size(11.5).color(col));
                    }
                });
            });

            if !diff.removed.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("Removed since last save:").size(11.0).color(pal.danger));
                for rem in &diff.removed {
                    ui.label(
                        RichText::new(format!("- {rem}"))
                            .monospace()
                            .size(11.0)
                            .color(pal.danger),
                    );
                }
            }
        });
}

fn draw_routing_set_preview(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    let Some(set) = state.selected_set() else {
        ui.label(RichText::new("No Routing Set selected.").color(pal.text_muted));
        return;
    };
    let init_ov = state.session_initial_pid.get(&set.id).map(String::as_str);
    let (filename, content) = match set.mode {
        RoutingMode::LlamaSwap => (
            "llama-swap.preview.yaml",
            build_routing_set_yaml(&state.cfg, set, state.rpc_online, init_ov, false),
        ),
        RoutingMode::LlamaIni => (
            "models.preview.ini",
            build_routing_set_ini(&state.cfg, set, state.rpc_online, init_ov),
        ),
    };

    match content {
        Ok(text) => {
            ui.horizontal(|ui| {
                if strip_button(ui, pal, "Copy", false).clicked() {
                    copy_to_clipboard(&text);
                    actions.push(AppAction::SetStatus(format!("Copied {filename} to clipboard.")));
                }
                if strip_button(ui, pal, "Open in Editor", false).clicked() {
                    open_text_in_editor(filename, &text);
                }
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("drawer_yaml_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    recessed_card_frame(pal).show(ui, |ui| {
                        let mut view = text;
                        ui.add(
                            egui::TextEdit::multiline(&mut view)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(ui.available_width())
                                .interactive(false),
                        );
                    });
                });
        }
        Err(e) => {
            ui.label(RichText::new(e).color(pal.danger));
        }
    }
}

fn draw_help_tab(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    ui.horizontal(|ui| {
        if strip_button(ui, pal, "Reload help.md", false).clicked() {
            actions.push(AppAction::ReloadHelp);
        }
    });
    ui.add_space(6.0);

    let Some(prof) = state.selected_profile() else {
        ui.label(RichText::new("Select a profile to view matched notes.").color(pal.text_muted));
        return;
    };
    let (_, _, schema) = state.cfg.resolve_profile_engine(prof);
    let sections = lookup_help(
        &state.help_map,
        &prof.help_key,
        &schema.schema_id,
        &prof.help_variant,
    );

    if sections.is_empty() {
        ui.label(
            RichText::new(
                "No help.md notes matched this profile. Tag notes with <!-- @model: key | @engine: llama_cpp -->.",
            )
            .size(12.0)
            .color(pal.text_muted),
        );
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("drawer_help_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (heading, body) in sections {
                ui.label(RichText::new(heading).size(13.0).strong().color(pal.accent));
                recessed_card_frame(pal).show(ui, |ui| {
                    ui.label(RichText::new(body).size(12.0).color(pal.text_primary));
                });
                ui.add_space(6.0);
            }
        });
}

fn diff_color(pal: &Palette, kind: DiffKind) -> egui::Color32 {
    match kind {
        DiffKind::Unchanged => pal.text_primary,
        DiffKind::Added => pal.success,
        DiffKind::Modified => pal.warning,
    }
}