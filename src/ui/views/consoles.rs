//! MODULE: src/ui/views/consoles.rs
//! OWNS: Native OS popout Engine & Frontend console viewports + docked bottom Error & Diagnostics Log.
//! DEPENDS_ON: app::{AppAction, AppState}, eframe::egui, platform, ui::kit
//! INVARIANTS: Native OS popout windows via `show_viewport_immediate`; closing console keeps server alive.
//! TESTS: tests/arch_guards.rs

use crate::app::{AppAction, AppState};
use crate::platform::{copy_to_clipboard, open_text_in_editor};
use crate::ui::kit::{
    Palette, capsule_toggle_labeled, matches_filter, semibold_family,
};
use eframe::egui::{
    self, Align, Color32, Context, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui,
    Vec2, ViewportBuilder, ViewportId,
};

pub fn engine_console_vp_id() -> ViewportId {
    ViewportId::from_hash_of("ai_cc_llama_console_vp")
}

pub fn frontend_console_vp_id() -> ViewportId {
    ViewportId::from_hash_of("ai_cc_owu_console_vp")
}

/// Renders native OS popout windows for Engine Console and Frontend/OWU Console.
pub fn draw_floating_consoles(
    ctx: &Context,
    state: &mut AppState,
    pal: &Palette,
    actions: &mut Vec<AppAction>,
) {
    if state.show_engine_console {
        let mut close_req = false;
        let running = state.procs.backend;
        let speed = state.process.speed.metrics;
        let active_model = state
            .swap_running
            .as_ref()
            .and_then(|v| v.first())
            .map(|m| m.model.clone())
            .unwrap_or_default();

        let builder = ViewportBuilder::default()
            .with_title("Engine / llama-swap - Live Console")
            .with_inner_size([880.0, 500.0])
            .with_min_inner_size([520.0, 280.0]);

        ctx.show_viewport_immediate(engine_console_vp_id(), builder, |ui, _class| {
            if ui.ctx().input(|i| i.viewport().close_requested()) {
                close_req = true;
                return;
            }
            render_console_body(
                ui,
                engine_console_vp_id(),
                "Engine / llama-swap - Live Console",
                pal.accent,
                running,
                true,
                Some((speed.pp_tps, speed.tg_tps, speed.active, active_model.as_str())),
                &mut state.process.engine_console,
                &mut close_req,
            );
        });
        if close_req {
            actions.push(AppAction::ToggleEngineConsole);
        }
    }

    if state.show_frontend_console {
        let mut close_req = false;
        let running = state.procs.frontend;
        let title = format!("{} - Live Console", state.cfg.frontend.effective_name());
        let builder = ViewportBuilder::default()
            .with_title(title.clone())
            .with_inner_size([880.0, 500.0])
            .with_min_inner_size([520.0, 280.0]);

        ctx.show_viewport_immediate(frontend_console_vp_id(), builder, |ui, _class| {
            if ui.ctx().input(|i| i.viewport().close_requested()) {
                close_req = true;
                return;
            }
            render_console_body(
                ui,
                frontend_console_vp_id(),
                &title,
                Color32::from_rgb(52, 211, 153),
                running,
                false,
                None,
                &mut state.process.frontend_console,
                &mut close_req,
            );
        });
        if close_req {
            actions.push(AppAction::ToggleFrontendConsole);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_console_body(
    ui: &mut Ui,
    vp_id: ViewportId,
    title: &str,
    accent: Color32,
    running: bool,
    is_engine: bool,
    speed_info: Option<(Option<f64>, Option<f64>, bool, &str)>,
    console: &mut crate::runtime::ConsoleBuffer,
    close_req: &mut bool,
) {
    let filter_id = egui::Id::from(vp_id).with("filter");
    let scroll_id = egui::Id::from(vp_id).with("auto_scroll");
    let copy_id = egui::Id::from(vp_id).with("copied_at");
    let now = ui.ctx().input(|i| i.time);
    let mut filter = ui.ctx().data(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
    let mut auto_scroll = ui.ctx().data(|d| d.get_temp::<bool>(scroll_id).unwrap_or(true));
    let recently_copied = ui.ctx().data(|d| d.get_temp::<f64>(copy_id)).is_some_and(|t| (now - t) < 2.5);

    let oled_pal = Palette::for_theme(crate::config::ThemeMode::OledBlack, [accent.r(), accent.g(), accent.b()]);
    let frame = Frame::NONE.fill(Color32::BLACK).inner_margin(Margin::same(10));

    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        let (mut copy_all, mut copy_last, mut notepad, mut clear) = (false, false, false, false);
        ui.horizontal_wrapped(|ui| {
            let (st_txt, st_col) = if running { ("LIVE", Color32::from_rgb(52, 211, 153)) } else { ("STOPPED", Color32::from_rgb(251, 191, 36)) };
            let (dr, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
            ui.painter().circle_filled(dr.center(), 4.0, st_col);
            ui.add(egui::Label::new(RichText::new(st_txt).size(11.5).family(semibold_family()).color(st_col)).selectable(false));
            ui.add(egui::Label::new(RichText::new(title).size(12.5).family(semibold_family()).color(accent)).selectable(false));
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Filter logs...").desired_width(150.0));
            capsule_toggle_labeled(ui, &oled_pal, &mut auto_scroll, "Auto-scroll");
            if recently_copied {
                ui.add(egui::Label::new(RichText::new("Copied!").strong().color(Color32::from_rgb(52, 211, 153))).selectable(false));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Hide").clicked() { *close_req = true; }
                if ui.button("Clear").clicked() { clear = true; }
                if ui.button("Notepad").clicked() { notepad = true; }
                let b_col = Color32::from_rgb(96, 165, 250);
                if ui.add(egui::Button::new(RichText::new("Copy All").family(semibold_family()).color(b_col)).fill(Color32::BLACK).stroke(Stroke::new(1.15, b_col))).clicked() { copy_all = true; }
                let e_col = Color32::from_rgb(52, 211, 153);
                if ui.add(egui::Button::new(RichText::new("Copy Last 40").family(semibold_family()).color(e_col)).fill(Color32::BLACK).stroke(Stroke::new(1.15, e_col))).clicked() { copy_last = true; }
            });
        });

        if clear { console.clear(); }

        let filtered: Vec<&str> = console.lines.iter().map(String::as_str).filter(|l| matches_filter(&filter, &[l])).collect();
        let all_text = console.lines.iter().cloned().collect::<Vec<_>>().join("\n");
        if copy_all {
            let _ = copy_to_clipboard(&all_text);
            ui.ctx().data_mut(|d| d.insert_temp(copy_id, now));
        }
        if copy_last {
            let start = filtered.len().saturating_sub(40);
            let _ = copy_to_clipboard(&filtered[start..].join("\n"));
            ui.ctx().data_mut(|d| d.insert_temp(copy_id, now));
        }
        if notepad {
            open_text_in_editor(if is_engine { "llama_console.txt" } else { "owu_console.txt" }, &all_text);
        }

        if let Some((pp, tg, active, model)) = speed_info {
            let pp_s = pp.map(|v| format!("{v:.1} t/s")).unwrap_or_else(|| "--".to_string());
            let tg_s = tg.map(|v| format!("{v:.1} t/s")).unwrap_or_else(|| "--".to_string());
            let (ptxt, pcol) = if active { ("GENERATING", Color32::from_rgb(52, 211, 153)) } else if running { ("IDLE (LOCKED)", Color32::from_rgb(148, 163, 184)) } else { ("STOPPED", Color32::from_rgb(100, 116, 139)) };
            ui.add_space(4.0);
            Frame::NONE.fill(Color32::BLACK).stroke(Stroke::new(1.0, Color32::from_rgb(48, 54, 70))).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.5, pcol);
                    ui.add(egui::Label::new(RichText::new(ptxt).size(10.5).family(semibold_family()).color(pcol)).selectable(false));
                    ui.separator();
                    ui.add(egui::Label::new(RichText::new(format!("PP: {pp_s}")).size(11.0).monospace().color(Color32::from_rgb(226, 232, 240))).selectable(false));
                    ui.separator();
                    ui.add(egui::Label::new(RichText::new(format!("TG: {tg_s}")).size(11.0).monospace().color(if active { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(226, 232, 240) })).selectable(false));
                    if !model.is_empty() {
                        ui.separator();
                        ui.add(egui::Label::new(RichText::new(format!("Model: {model}")).size(10.5).color(Color32::from_rgb(148, 163, 184))).selectable(false));
                    }
                });
            });
        }

        let shown_start = filtered.len().saturating_sub(600);
        let display_text = filtered[shown_start..].join("\n");
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(format!("Showing last {} of {} lines (total: {}) - Closing this window keeps the server running.", filtered.len() - shown_start, filtered.len(), console.lines.len())).size(11.0).color(Color32::from_rgb(138, 146, 162))).selectable(false));
        ui.add_space(4.0);

        Frame::NONE.fill(Color32::BLACK).stroke(Stroke::new(1.0, Color32::from_rgb(48, 54, 70))).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(8)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt((vp_id, "log_scroll")).auto_shrink([false, false]).stick_to_bottom(auto_scroll).show(ui, |ui| {
                let mut slice: &str = if display_text.is_empty() { "Waiting for server output... Start a Routing Set or Model Profile from AI Control Center." } else { display_text.as_str() };
                ui.add(egui::TextEdit::multiline(&mut slice).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(26));
            });
        });
    });

    ui.ctx().data_mut(|d| {
        d.insert_temp(filter_id, filter);
        d.insert_temp(scroll_id, auto_scroll);
    });
}

/// Exact v1.9.0 docked bottom Error & Diagnostics Log panel rendered inside the main window.
pub fn draw_bottom_error_log(
    ui: &mut Ui,
    state: &AppState,
    pal: &Palette,
    height: f32,
    actions: &mut Vec<AppAction>,
) {
    let err_hdr = if pal.is_light { Color32::from_rgb(185, 28, 28) } else { Color32::from_rgb(248, 113, 113) };
    let full_log = if state.process.error_logs.is_empty() {
        "No errors logged yet.".to_string()
    } else {
        state.process.error_logs.join("\n\n")
    };
    let w = (ui.available_width() - 2.0).max(320.0);
    Frame::NONE
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width((w - 22.0).max(240.0));
            ui.set_max_width((w - 22.0).max(240.0));
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new("ERROR & DIAGNOSTICS LOG (SELECTABLE)").family(semibold_family()).color(err_hdr)).selectable(false));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Close").clicked() { actions.push(AppAction::ToggleErrorLog); }
                    if ui.button("Clear Log").clicked() { actions.push(AppAction::ClearErrors); }
                    if ui.button("Notepad").clicked() { open_text_in_editor("error_log.txt", &full_log); }
                    let copy_btn = if pal.is_oled {
                        egui::Button::new(RichText::new("Copy Error Log").family(semibold_family()).color(pal.accent)).fill(Color32::BLACK).stroke(Stroke::new(1.2, pal.accent))
                    } else {
                        egui::Button::new(RichText::new("Copy Error Log").family(semibold_family()).color(pal.on_accent)).fill(pal.accent)
                    };
                    if ui.add(copy_btn).clicked() {
                        let _ = copy_to_clipboard(&full_log);
                        actions.push(AppAction::SetStatus("Copied error log to clipboard!".into()));
                    }
                });
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("cc_v19_err_scroll").max_height((height - 56.0).max(60.0)).show(ui, |ui| {
                let mut slice: &str = full_log.as_str();
                ui.add(egui::TextEdit::multiline(&mut slice).font(egui::TextStyle::Monospace).desired_rows(4).desired_width(f32::INFINITY));
            });
        });
}