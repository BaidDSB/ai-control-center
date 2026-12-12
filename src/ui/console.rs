use super::fonts::semibold_family;
use super::theme::{palette_for, pasteable_singleline};
use super::widgets::capsule_toggle_labeled;
use crate::config::ThemeMode;
use crate::runtime::{self, ProcStatus, SharedConsole, UiNotifier, UiNotifyTarget};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) fn llama_vp_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("ai_cc_llama_console_vp")
}

pub(crate) fn owu_vp_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("ai_cc_owu_console_vp")
}

pub(crate) fn console_notifier(ctx: egui::Context, vp_id: egui::ViewportId) -> UiNotifier {
    Arc::new(move |target| match target {
        UiNotifyTarget::Root => ctx.request_repaint_of(egui::ViewportId::ROOT),
        UiNotifyTarget::Console => ctx.request_repaint_of(vp_id),
        UiNotifyTarget::Both => {
            ctx.request_repaint_of(vp_id);
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_console_viewport(
    ctx: &egui::Context,
    vp_id: egui::ViewportId,
    title: &'static str,
    accent: egui::Color32,
    open_flag: Arc<AtomicBool>,
    console: SharedConsole,
    procs: Arc<Mutex<ProcStatus>>,
    is_llama: bool,
) {
    if !open_flag.load(Ordering::Relaxed) {
        return;
    }

    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([880.0, 500.0])
        .with_min_inner_size([520.0, 280.0]);

    ctx.show_viewport_deferred(vp_id, builder, move |ui, _class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            open_flag.store(false, Ordering::Relaxed);
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            return;
        }

        let running = procs
            .lock()
            .map(|p| if is_llama { p.llama } else { p.owu })
            .unwrap_or(false);

        let frame = egui::Frame::new()
            .fill(egui::Color32::BLACK)
            .inner_margin(egui::Margin::same(10));

        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let mut copy_all_req = false;
            let mut copy_last_req = false;
            let mut notepad_req = false;
            let mut clear_req = false;
            let mut hide_req = false;

            let copy_id = egui::Id::from(vp_id).with("copied_at");
            let now = ui.ctx().input(|i| i.time);
            let recently_copied = ui
                .ctx()
                .data(|d| d.get_temp::<f64>(copy_id))
                .map(|t| (now - t) < 2.5)
                .unwrap_or(false);

            let (auto_scroll, filter_lower, filtered_lines, total_lines, full_text) = {
                let mut guard = console.lock().unwrap();
                ui.horizontal_wrapped(|ui| {
                    let (st_txt, st_col) = if running {
                        ("LIVE", egui::Color32::from_rgb(52, 211, 153))
                    } else {
                        ("STOPPED", egui::Color32::from_rgb(251, 191, 36))
                    };
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 4.0, st_col);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(st_txt)
                                .size(11.5)
                                .family(semibold_family())
                                .color(st_col),
                        )
                        .selectable(false),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .size(12.5)
                                .family(semibold_family())
                                .color(accent),
                        )
                        .selectable(false),
                    );
                    ui.separator();
                    pasteable_singleline(ui, &mut guard.filter, 150.0, "Filter logs...");
                    let console_pal = palette_for(
                        ThemeMode::OledBlack,
                        [accent.r(), accent.g(), accent.b()],
                        false,
                    );
                    capsule_toggle_labeled(ui, console_pal, &mut guard.auto_scroll, "Auto-scroll");

                    if recently_copied {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Copied!")
                                    .strong()
                                    .color(egui::Color32::from_rgb(52, 211, 153)),
                            )
                            .selectable(false),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Hide").clicked() {
                            hide_req = true;
                        }
                        if ui.button("Clear").clicked() {
                            clear_req = true;
                        }
                        if ui.button("Notepad").clicked() {
                            notepad_req = true;
                        }
                        let blue_ol = egui::Color32::from_rgb(96, 165, 250);
                        let copy_all_btn = egui::Button::new(
                            egui::RichText::new("Copy All")
                                .family(semibold_family())
                                .color(blue_ol),
                        )
                        .fill(egui::Color32::BLACK)
                        .stroke(egui::Stroke::new(1.15, blue_ol));
                        if ui.add(copy_all_btn).clicked() {
                            copy_all_req = true;
                        }
                        let em_ol = egui::Color32::from_rgb(52, 211, 153);
                        let copy_last_btn = egui::Button::new(
                            egui::RichText::new("Copy Last 40")
                                .family(semibold_family())
                                .color(em_ol),
                        )
                        .fill(egui::Color32::BLACK)
                        .stroke(egui::Stroke::new(1.15, em_ol));
                        if ui.add(copy_last_btn).clicked() {
                            copy_last_req = true;
                        }
                    });
                });

                if clear_req {
                    guard.clear();
                }

                let flt = guard.filter.trim().to_ascii_lowercase();
                let list: Vec<String> = if flt.is_empty() {
                    guard.lines.iter().cloned().collect()
                } else {
                    guard
                        .lines
                        .iter()
                        .filter(|l| l.to_ascii_lowercase().contains(&flt))
                        .cloned()
                        .collect()
                };
                let all = guard.full_text();
                (guard.auto_scroll, flt, list, guard.total_lines, all)
            };

            if copy_all_req && runtime::copy_to_clipboard(&full_text) {
                ui.ctx().data_mut(|d| d.insert_temp(copy_id, now));
            }
            if copy_last_req {
                let start = filtered_lines.len().saturating_sub(40);
                let tail = filtered_lines[start..].join("\n");
                if runtime::copy_to_clipboard(&tail) {
                    ui.ctx().data_mut(|d| d.insert_temp(copy_id, now));
                }
            }
            if notepad_req {
                let fname = if is_llama {
                    "llama_console.txt"
                } else {
                    "owu_console.txt"
                };
                runtime::open_text_in_notepad(fname, &full_text);
            }
            if hide_req {
                open_flag.store(false, Ordering::Relaxed);
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                return;
            }

            let shown_start = filtered_lines.len().saturating_sub(600);
            let display_text = filtered_lines[shown_start..].join("\n");

            if is_llama {
                let sp = runtime::backend_speed_snapshot();
                let (phase_txt, phase_col) = match sp.phase {
                    runtime::InferencePhase::Prefilling => ("PREFILLING", accent),
                    runtime::InferencePhase::Generating => {
                        ("GENERATING", egui::Color32::from_rgb(52, 211, 153))
                    }
                    runtime::InferencePhase::Idle => {
                        if running {
                            ("IDLE (LOCKED)", egui::Color32::from_rgb(148, 163, 184))
                        } else {
                            ("STOPPED", egui::Color32::from_rgb(100, 116, 139))
                        }
                    }
                };
                let pp_s = super::widgets::format_tok_s(sp.pp_tok_s);
                let tg_s = super::widgets::format_tok_s(sp.tg_tok_s);
                let pt_tag = sp
                    .prompt_tokens
                    .map(|n| format!(" ({n} tok)"))
                    .unwrap_or_default();
                let gt_tag = sp
                    .gen_tokens
                    .map(|n| format!(" ({n} tok)"))
                    .unwrap_or_default();

                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(egui::Color32::BLACK)
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 54, 70)))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (dr, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.5, phase_col);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(phase_txt)
                                        .size(10.5)
                                        .family(semibold_family())
                                        .color(phase_col),
                                )
                                .selectable(false),
                            );
                            ui.separator();
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("PP: {pp_s}{pt_tag}"))
                                        .size(11.0)
                                        .monospace()
                                        .color(if sp.phase == runtime::InferencePhase::Prefilling {
                                            accent
                                        } else {
                                            egui::Color32::from_rgb(226, 232, 240)
                                        }),
                                )
                                .selectable(false),
                            );
                            ui.separator();
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("TG: {tg_s}{gt_tag}"))
                                        .size(11.0)
                                        .monospace()
                                        .color(if sp.phase == runtime::InferencePhase::Generating {
                                            egui::Color32::from_rgb(52, 211, 153)
                                        } else {
                                            egui::Color32::from_rgb(226, 232, 240)
                                        }),
                                )
                                .selectable(false),
                            );
                            if !sp.active_model.is_empty() {
                                ui.separator();
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(format!("Model: {}", sp.active_model))
                                            .size(10.5)
                                            .color(egui::Color32::from_rgb(148, 163, 184)),
                                    )
                                    .selectable(false),
                                );
                            }
                        });
                    });
            }

            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Showing last {} of {} lines (total: {}){} — Closing this window keeps the server running.",
                        filtered_lines.len() - shown_start,
                        filtered_lines.len(),
                        total_lines,
                        if filter_lower.is_empty() { "" } else { " [filtered]" }
                    ))
                    .size(11.0)
                    .color(egui::Color32::from_rgb(138, 146, 162)),
                )
                .selectable(false),
            );
            ui.add_space(4.0);

            egui::Frame::new()
                .fill(egui::Color32::BLACK)
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 54, 70)))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt((vp_id, "log_scroll"))
                        .auto_shrink([false, false])
                        .stick_to_bottom(auto_scroll)
                        .show(ui, |ui| {
                            let mut view_slice: &str = if display_text.is_empty() {
                                "Waiting for server output... Start a Routing Set or Model Profile from AI Control Center."
                            } else {
                                display_text.as_str()
                            };
                            ui.add(
                                egui::TextEdit::multiline(&mut view_slice)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(26),
                            );
                        });
                });
        });
    });
}