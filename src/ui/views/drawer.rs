//! MODULE: src/ui/views/drawer.rs
//! OWNS: Collapsible right drawer (`Code / YAML` with wrapped color-coded CLI diff + Plus `Help` viewer).
//! DEPENDS_ON: app, config, eframe::egui, plan, platform, ui::kit
//! INVARIANTS: All CLI, YAML, and Help text stays strictly wrapped inside its recessed well.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState, CodePreviewScope};
use crate::config::RoutingMode;
use crate::plan::{
    CliDiffResult, DiffKind, PlanRequest, build_engine_plan, build_routing_set_ini,
    build_routing_set_yaml, compute_cli_diff, format_cli_preview, quote_arg,
};
use crate::platform::{copy_to_clipboard, open_text_in_editor};
use crate::ui::kit::{
    MiniIcon, Palette, mini_icon_button, pill_badge, recessed_card_frame, segmented_control,
    strip_button,
};
use eframe::egui::{self, Color32, FontId, RichText, TextFormat, Ui};

#[cfg(feature = "plus")]
use crate::app::RightDrawerTab;
#[cfg(feature = "plus")]
use crate::config::{AppConfig, lookup_help};
#[cfg(feature = "plus")]
use crate::platform::open_file_in_editor;

pub fn draw_right_drawer(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    ui.horizontal(|ui| {
        #[cfg(feature = "plus")]
        {
            let mut tab = state.drawer_tab;
            if segmented_control(ui, pal, &mut tab, &[(RightDrawerTab::CodeYaml, "Code / YAML"), (RightDrawerTab::Help, "Help")]) {
                actions.push(AppAction::SetDrawerTab(tab));
            }
        }
        #[cfg(not(feature = "plus"))]
        {
            ui.label(RichText::new("Code / YAML").size(12.5).strong().color(pal.text_primary));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if mini_icon_button(ui, pal, MiniIcon::Close, "Close drawer", false).clicked() {
                actions.push(AppAction::ToggleDrawer);
            }
        });
    });
    ui.separator();

    #[cfg(feature = "plus")]
    if state.drawer_tab == RightDrawerTab::Help {
        draw_help_tab(ui, state, pal, actions);
        return;
    }

    draw_code_yaml_tab(ui, state, pal, actions);
}

fn draw_code_yaml_tab(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let mut scope = state.code_scope;
    ui.horizontal(|ui| {
        if segmented_control(ui, pal, &mut scope, &[(CodePreviewScope::ProfileCli, "Profile CLI"), (CodePreviewScope::RoutingSet, "Routing Set")]) {
            actions.push(AppAction::SetCodeScope(scope));
        }
    });
    ui.add_space(6.0);

    match scope {
        CodePreviewScope::ProfileCli => draw_profile_cli_preview(ui, state, pal, actions),
        CodePreviewScope::RoutingSet => draw_routing_set_preview(ui, state, pal, actions),
    }
}

fn build_diff_layout_job(diff: &CliDiffResult, pal: &Palette, max_width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width.max(120.0);
    job.wrap.break_anywhere = true;
    let mono = FontId::monospace(11.0);
    let mut first = true;

    let mut push_tok = |text: &str, col: Color32| {
        if !first {
            job.append(" ", 0.0, TextFormat::simple(mono.clone(), pal.text_muted));
        }
        first = false;
        job.append(text, 0.0, TextFormat::simple(mono.clone(), col));
    };

    for (env_s, kind) in &diff.env_diffs {
        push_tok(env_s, diff_color(pal, *kind));
    }
    if !diff.exe_name.is_empty() {
        push_tok(&diff.exe_name, pal.accent);
    }
    for (tok, kind) in &diff.tokens {
        let q = quote_arg(tok);
        push_tok(&q, diff_color(pal, *kind));
    }
    job
}

fn draw_profile_cli_preview(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let Some(prof) = state.selected_profile() else {
        ui.label(RichText::new("No profile selected.").color(pal.text_muted));
        return;
    };
    let port_s = prof.port.to_string();
    let cur_plan = match build_engine_plan(&state.cfg, prof, PlanRequest::direct_preview(&port_s)) {
        Ok(p) => p,
        Err(e) => {
            ui.add(egui::Label::new(RichText::new(e).color(pal.danger)).wrap());
            return;
        }
    };
    let exe_name = cur_plan.exe.file_name().and_then(|s| s.to_str()).unwrap_or("engine");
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

    ui.horizontal_wrapped(|ui| {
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

    let box_w = (ui.available_width() - 4.0).max(180.0);
    let inner_w = (box_w - 18.0).max(140.0);
    egui::ScrollArea::vertical().id_salt("drawer_cli_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(box_w);
        recessed_card_frame(pal).show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            let job = build_diff_layout_job(&diff, pal, inner_w);
            ui.add(egui::Label::new(job).wrap().selectable(true));
        });

        if !diff.removed.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Removed since last save:").size(11.0).color(pal.danger));
            recessed_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                for rem in &diff.removed {
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = inner_w;
                    job.wrap.break_anywhere = true;
                    job.append(&format!("- {rem}"), 0.0, TextFormat::simple(FontId::monospace(10.5), pal.danger));
                    ui.add(egui::Label::new(job).wrap().selectable(true));
                }
            });
        }
    });
}

fn draw_routing_set_preview(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    let Some(set) = state.selected_set() else {
        ui.label(RichText::new("No Routing Set selected.").color(pal.text_muted));
        return;
    };
    let collisions = state.cfg.detect_rpc_peer_collisions(set);
    for w in &collisions {
        ui.horizontal_wrapped(|ui| {
            pill_badge(ui, pal, "RPC/Peer Conflict", pal.warning);
            ui.add(egui::Label::new(RichText::new(w).size(11.0).color(pal.warning)).wrap());
        });
    }
    if !collisions.is_empty() { ui.add_space(4.0); }

    let init_ov = state.session_initial_pid.get(&set.id).map(String::as_str);
    let (filename, content) = match set.mode {
        RoutingMode::LlamaSwap => ("llama-swap.preview.yaml", build_routing_set_yaml(&state.cfg, set, state.rpc_online, init_ov, false)),
        RoutingMode::LlamaIni => ("models.preview.ini", build_routing_set_ini(&state.cfg, set, state.rpc_online, init_ov)),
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
            let box_w = (ui.available_width() - 4.0).max(180.0);
            let inner_w = (box_w - 18.0).max(140.0);
            egui::ScrollArea::vertical().id_salt("drawer_yaml_scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(box_w);
                recessed_card_frame(pal).show(ui, |ui| {
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    let mut slice: &str = text.as_str();
                    ui.add(egui::TextEdit::multiline(&mut slice).font(egui::TextStyle::Monospace).desired_width(inner_w));
                });
            });
        }
        Err(e) => {
            ui.add(egui::Label::new(RichText::new(e).color(pal.danger)).wrap());
        }
    }
}

#[cfg(feature = "plus")]
fn draw_help_tab(ui: &mut Ui, state: &AppState, pal: &Palette, actions: &mut Vec<AppAction>) {
    ui.horizontal(|ui| {
        if strip_button(ui, pal, "Edit help.md", false).clicked() {
            let path = AppConfig::resolve_config_relative(&state.config_dir, &state.cfg.paths.help_md);
            open_file_in_editor(&path);
        }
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
    let sections = lookup_help(&state.help_map, &prof.help_key, &schema.schema_id, &prof.help_variant);
    if sections.is_empty() {
        ui.add(egui::Label::new(RichText::new("No help.md notes matched this profile. Tag notes with <!-- @model: key | @engine: llama.cpp -->.").size(12.0).color(pal.text_muted)).wrap());
        return;
    }

    let box_w = (ui.available_width() - 4.0).max(180.0);
    let inner_w = (box_w - 18.0).max(140.0);
    egui::ScrollArea::vertical().id_salt("drawer_help_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(box_w);
        for (heading, body) in sections {
            ui.label(RichText::new(heading).size(13.0).strong().color(pal.accent));
            recessed_card_frame(pal).show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.add(egui::Label::new(RichText::new(body).size(12.0).color(pal.text_primary)).wrap());
            });
            ui.add_space(6.0);
        }
    });
}

fn diff_color(pal: &Palette, kind: DiffKind) -> Color32 {
    match kind {
        DiffKind::Unchanged => pal.text_primary,
        DiffKind::Added => pal.success,
        DiffKind::Modified => pal.warning,
    }
}