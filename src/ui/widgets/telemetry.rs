use super::{recessed_subcard, ghost_badge};
use crate::ui::fonts::semibold_family;
use crate::ui::theme::UiPalette;
use eframe::egui;

/// Mission Center style telemetry meter: tabular monospace value + 5px rounded bar + optional sparkline.
#[allow(clippy::too_many_arguments)]
pub(crate) fn telemetry_meter(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    value_text: &str,
    ratio: f32,
    width: f32,
    history: Option<&[f32]>,
    hover_text: &str,
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let bar_col = if clamped >= 0.90 {
        egui::Color32::from_rgb(244, 63, 94) // Rose
    } else if clamped >= 0.72 {
        egui::Color32::from_rgb(245, 158, 11) // Amber
    } else {
        egui::Color32::from_rgb(16, 185, 129) // Emerald
    };

    let resp = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 28.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(label).size(10.5).color(pal.muted))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(value_text)
                                    .size(10.5)
                                    .monospace()
                                    .color(pal.text),
                            )
                            .selectable(false),
                        );
                    });
                });

                let bar_h = if history.is_some_and(|h| h.len() >= 2) {
                    12.0
                } else {
                    6.0
                };
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, bar_h), egui::Sense::hover());
                if ui.is_rect_visible(rect) {
                    if let Some(samples) = history
                        && samples.len() >= 2
                    {
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(4), pal.well_bg);
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(4),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let n = (samples.len() - 1) as f32;
                        let base_y = rect.bottom() - 1.0;
                        let pts: Vec<egui::Pos2> = samples
                            .iter()
                            .enumerate()
                            .map(|(idx, &v)| {
                                let x = rect.left() + 1.5 + (idx as f32 / n) * (rect.width() - 3.0);
                                let y = base_y - v.clamp(0.0, 1.0) * (rect.height() - 3.0);
                                egui::pos2(x, y)
                            })
                            .collect();

                        // Smooth translucent gradient underlay (egui::Mesh, zero idle CPU)
                        let mut mesh = egui::Mesh::default();
                        let top_col = egui::Color32::from_rgba_unmultiplied(
                            bar_col.r(),
                            bar_col.g(),
                            bar_col.b(),
                            if pal.is_light { 72 } else { 88 },
                        );
                        let bot_col = egui::Color32::from_rgba_unmultiplied(
                            bar_col.r(),
                            bar_col.g(),
                            bar_col.b(),
                            4,
                        );
                        for (i, p) in pts.iter().enumerate() {
                            let ti = mesh.vertices.len() as u32;
                            mesh.colored_vertex(*p, top_col);
                            mesh.colored_vertex(egui::pos2(p.x, base_y), bot_col);
                            if i > 0 {
                                let prev_t = ti - 2;
                                let prev_b = ti - 1;
                                mesh.add_triangle(prev_t, prev_b, ti);
                                mesh.add_triangle(prev_b, ti + 1, ti);
                            }
                        }
                        ui.painter().add(egui::Shape::mesh(mesh));
                        let last_pt = pts.last().copied();
                        ui.painter()
                            .add(egui::Shape::line(pts, egui::Stroke::new(1.5, bar_col)));
                        if let Some(lp) = last_pt {
                            ui.painter().circle_filled(lp, 2.0, bar_col);
                        }
                    } else {
                        let track_fill = if pal.is_oled {
                            egui::Color32::BLACK
                        } else {
                            pal.well_bg
                        };
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(3),
                            track_fill,
                        );
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(3),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let inner_w = (rect.width() - 2.0).max(0.0);
                        let fill_w =
                            (inner_w * clamped).max(if clamped > 0.01 { 4.0 } else { 0.0 });
                        if fill_w > 0.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                egui::pos2(rect.left() + 1.0, rect.top() + 1.0),
                                egui::vec2(fill_w.min(inner_w), (rect.height() - 2.0).max(2.0)),
                            );
                            ui.painter()
                                .rect_filled(fill_rect, egui::CornerRadius::same(2), bar_col);
                        }
                    }
                }
            },
        )
        .response;

    if !hover_text.is_empty() {
        resp.on_hover_text(hover_text);
    }
}

/// Apple macOS Storage-style segmented Pre-Launch VRAM Estimator bar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn vram_budget_bar(
    ui: &mut egui::Ui,
    pal: UiPalette,
    weights_gb: f64,
    kv_gb: f64,
    overhead_gb: f64,
    ram_offload_gb: f64,
    cap_gb: Option<f64>,
    is_approximate: bool,
    fit_tag: &str,
    fit_col: egui::Color32,
) {
    let total_gb = weights_gb + kv_gb + overhead_gb;
    let approx = if is_approximate { "~" } else { "" };
    let valid_cap = cap_gb.filter(|&c| c > 0.1);
    let denom = match valid_cap {
        Some(c) => total_gb.max(c),
        None => total_gb.max(1.0),
    };

    let col_w = pal.accent;
    let col_kv = egui::Color32::from_rgb(6, 182, 212); // Cyan
    let col_oh = egui::Color32::from_rgb(245, 158, 11); // Amber

    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("Est. VRAM  {approx}{total_gb:.1} GB"))
                        .size(11.5)
                        .family(semibold_family())
                        .color(fit_col),
                )
                .selectable(false),
            );
            if ram_offload_gb >= 0.05 {
                ghost_badge(
                    ui,
                    pal,
                    egui::Color32::from_rgb(168, 85, 247),
                    &format!("RAM {ram_offload_gb:.1} GB"),
                );
            }
            if !fit_tag.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ghost_badge(ui, pal, fit_col, fit_tag);
                });
            }
        });

        ui.add_space(5.0);
        let bar_w = ui.available_width().max(120.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 10.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let track = if pal.is_oled {
                egui::Color32::BLACK
            } else {
                pal.card_bg
            };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(5), track);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(5),
                egui::Stroke::new(1.0, pal.item_border),
                egui::StrokeKind::Inside,
            );

            let mut x = rect.left() + 1.5;
            let max_x = rect.right() - 1.5;
            let usable = (rect.width() - 3.0).max(1.0);
            let gap = 1.5;
            for &(seg_gb, seg_col) in &[(weights_gb, col_w), (kv_gb, col_kv), (overhead_gb, col_oh)]
            {
                if seg_gb <= 0.0 || x >= max_x {
                    continue;
                }
                let raw_w = (seg_gb / denom) as f32 * usable;
                let seg_w = (raw_w - gap).clamp(3.0, (max_x - x).max(0.0));
                let srect = egui::Rect::from_min_max(
                    egui::pos2(x, rect.top() + 1.5),
                    egui::pos2((x + seg_w).min(max_x), rect.bottom() - 1.5),
                );
                ui.painter()
                    .rect_filled(srect, egui::CornerRadius::same(3), seg_col);
                x = (x + seg_w + gap).min(max_x);
            }

            // Local GPU capacity ceiling tick when total exceeds local VRAM
            if let Some(c) = valid_cap
                && total_gb > c + 0.05
            {
                let tick_x = rect.left() + 1.5 + ((c / denom) as f32 * usable);
                let tick_col = if pal.is_light {
                    egui::Color32::from_rgb(31, 29, 26)
                } else {
                    egui::Color32::WHITE
                };
                ui.painter().line_segment(
                    [
                        egui::pos2(tick_x, rect.top() - 1.0),
                        egui::pos2(tick_x, rect.bottom() + 1.0),
                    ],
                    egui::Stroke::new(1.6, tick_col),
                );
            }
        }

        // Apple Storage-style dot legend row
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for &(lbl, val, col) in &[
                ("Weights", weights_gb, col_w),
                ("KV Cache", kv_gb, col_kv),
                ("Compute Buf", overhead_gb, col_oh),
            ] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (drect, _) =
                        ui.allocate_exact_size(egui::vec2(7.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.0, col);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{lbl} {val:.1} GB"))
                                .size(9.8)
                                .monospace()
                                .color(pal.muted),
                        )
                        .selectable(false),
                    );
                });
            }
        });
    });
}


/// Push one normalized [0.0..=1.0] sample into a fixed-cap ring buffer (used by 2.5s telemetry ticks).
pub(crate) fn push_telemetry_sample(buf: &mut Vec<f32>, val: f32, cap: usize) {
    if cap == 0 {
        return;
    }
    if buf.len() >= cap {
        let excess = buf.len() + 1 - cap;
        buf.drain(0..excess);
    }
    buf.push(val.clamp(0.0, 1.0));
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TelemetryDensity {
    #[default]
    Full,
    NoSparkline,
    NumbersOnly,
}

/// Resolves Strip 2 telemetry display mode with 24px hysteresis to avoid flickering near breakpoints.
pub(crate) fn resolve_telemetry_density(
    avail_w: f32,
    prev: TelemetryDensity,
    bars_needed_w: f32,
    full_needed_w: f32,
    want_sparkline: bool,
) -> TelemetryDensity {
    const HYST: f32 = 24.0;
    match prev {
        TelemetryDensity::NumbersOnly => {
            if avail_w < bars_needed_w + HYST {
                TelemetryDensity::NumbersOnly
            } else if want_sparkline && avail_w < full_needed_w + HYST {
                TelemetryDensity::NoSparkline
            } else {
                TelemetryDensity::Full
            }
        }
        TelemetryDensity::NoSparkline => {
            if avail_w < bars_needed_w {
                TelemetryDensity::NumbersOnly
            } else if !want_sparkline || avail_w >= full_needed_w + HYST {
                TelemetryDensity::Full
            } else {
                TelemetryDensity::NoSparkline
            }
        }
        TelemetryDensity::Full => {
            if avail_w < bars_needed_w {
                TelemetryDensity::NumbersOnly
            } else if want_sparkline && avail_w < full_needed_w {
                TelemetryDensity::NoSparkline
            } else {
                TelemetryDensity::Full
            }
        }
    }
}

fn ratio_semantic_color(ratio: f32, is_light: bool) -> egui::Color32 {
    if ratio >= 0.90 {
        if is_light {
            egui::Color32::from_rgb(185, 28, 28)
        } else {
            egui::Color32::from_rgb(244, 63, 94)
        }
    } else if ratio >= 0.72 {
        if is_light {
            egui::Color32::from_rgb(168, 98, 8)
        } else {
            egui::Color32::from_rgb(245, 158, 11)
        }
    } else if is_light {
        egui::Color32::from_rgb(14, 124, 78)
    } else {
        egui::Color32::from_rgb(16, 185, 129)
    }
}

fn llm_vram_color(llm_mib: u64, is_light: bool, muted: egui::Color32) -> egui::Color32 {
    if llm_mib == 0 {
        muted
    } else if is_light {
        egui::Color32::from_rgb(8, 120, 145)
    } else {
        egui::Color32::from_rgb(34, 211, 238)
    }
}

/// Dual-bar VRAM meter inside a single horizontal slot: Total VRAM bar on top, LLM bar right below on the same scale.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dual_vram_meter(
    ui: &mut egui::Ui,
    pal: UiPalette,
    total_label: &str,
    total_value: &str,
    total_ratio: f32,
    llm_label: &str,
    llm_value: &str,
    llm_ratio: f32,
    llm_mib: u64,
    width: f32,
    history: Option<&[f32]>,
    hover_text: &str,
) {
    let clamped_tot = total_ratio.clamp(0.0, 1.0);
    let clamped_llm = llm_ratio.clamp(0.0, 1.0);
    let tot_bar_col = if clamped_tot >= 0.90 {
        egui::Color32::from_rgb(244, 63, 94)
    } else if clamped_tot >= 0.72 {
        egui::Color32::from_rgb(245, 158, 11)
    } else {
        egui::Color32::from_rgb(16, 185, 129)
    };
    let llm_bar_col = if pal.is_light {
        egui::Color32::from_rgb(8, 145, 178)
    } else {
        egui::Color32::from_rgb(34, 211, 238)
    };
    let llm_txt_col = llm_vram_color(llm_mib, pal.is_light, pal.muted);
    let has_spark = history.is_some_and(|h| h.len() >= 2);
    let total_h = if has_spark { 40.0 } else { 36.0 };

    let resp = ui
        .allocate_ui_with_layout(
            egui::vec2(width, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;

                // Row 1: Total VRAM label + value
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(total_label).size(9.8).color(pal.muted))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(total_value)
                                    .size(9.8)
                                    .monospace()
                                    .color(pal.text),
                            )
                            .selectable(false),
                        );
                    });
                });

                // Bar 1: Total VRAM (or rolling sparkline when enabled)
                let bar1_h = if has_spark { 8.0 } else { 4.5 };
                let (rect1, _) =
                    ui.allocate_exact_size(egui::vec2(width, bar1_h), egui::Sense::hover());
                if ui.is_rect_visible(rect1) {
                    if let Some(samples) = history
                        && samples.len() >= 2
                    {
                        ui.painter()
                            .rect_filled(rect1, egui::CornerRadius::same(3), pal.well_bg);
                        ui.painter().rect_stroke(
                            rect1,
                            egui::CornerRadius::same(3),
                            egui::Stroke::new(1.0, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let n = (samples.len() - 1) as f32;
                        let base_y = rect1.bottom() - 1.0;
                        let pts: Vec<egui::Pos2> = samples
                            .iter()
                            .enumerate()
                            .map(|(idx, &v)| {
                                let x =
                                    rect1.left() + 1.5 + (idx as f32 / n) * (rect1.width() - 3.0);
                                let y = base_y - v.clamp(0.0, 1.0) * (rect1.height() - 2.0);
                                egui::pos2(x, y)
                            })
                            .collect();
                        ui.painter()
                            .add(egui::Shape::line(pts, egui::Stroke::new(1.3, tot_bar_col)));
                    } else {
                        let track_fill = if pal.is_oled {
                            egui::Color32::BLACK
                        } else {
                            pal.well_bg
                        };
                        ui.painter()
                            .rect_filled(rect1, egui::CornerRadius::same(2), track_fill);
                        ui.painter().rect_stroke(
                            rect1,
                            egui::CornerRadius::same(2),
                            egui::Stroke::new(0.8, pal.item_border),
                            egui::StrokeKind::Inside,
                        );
                        let inner_w = (rect1.width() - 2.0).max(0.0);
                        let fill_w = (inner_w * clamped_tot)
                            .max(if clamped_tot > 0.01 { 3.0 } else { 0.0 });
                        if fill_w > 0.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                egui::pos2(rect1.left() + 1.0, rect1.top() + 0.8),
                                egui::vec2(fill_w.min(inner_w), (rect1.height() - 1.6).max(2.0)),
                            );
                            ui.painter().rect_filled(
                                fill_rect,
                                egui::CornerRadius::same(2),
                                tot_bar_col,
                            );
                        }
                    }
                }

                // Row 2: LLM label + value
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(llm_label).size(9.5).color(pal.muted))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(llm_value)
                                    .size(9.5)
                                    .monospace()
                                    .color(llm_txt_col),
                            )
                            .selectable(false),
                        );
                    });
                });

                // Bar 2: LLM VRAM on exact same scale as Total VRAM
                let (rect2, _) =
                    ui.allocate_exact_size(egui::vec2(width, 4.5), egui::Sense::hover());
                if ui.is_rect_visible(rect2) {
                    let track_fill = if pal.is_oled {
                        egui::Color32::BLACK
                    } else {
                        pal.well_bg
                    };
                    ui.painter()
                        .rect_filled(rect2, egui::CornerRadius::same(2), track_fill);
                    ui.painter().rect_stroke(
                        rect2,
                        egui::CornerRadius::same(2),
                        egui::Stroke::new(0.8, pal.item_border),
                        egui::StrokeKind::Inside,
                    );
                    let inner_w = (rect2.width() - 2.0).max(0.0);
                    let fill_w = if llm_mib > 0 {
                        (inner_w * clamped_llm).max(3.0)
                    } else {
                        0.0
                    };
                    if fill_w > 0.0 {
                        let fill_rect = egui::Rect::from_min_size(
                            egui::pos2(rect2.left() + 1.0, rect2.top() + 0.8),
                            egui::vec2(fill_w.min(inner_w), (rect2.height() - 1.6).max(2.0)),
                        );
                        ui.painter().rect_filled(
                            fill_rect,
                            egui::CornerRadius::same(2),
                            llm_bar_col,
                        );
                    }
                }
            },
        )
        .response;

    if !hover_text.is_empty() {
        resp.on_hover_text(hover_text);
    }
}

/// Space-saving 2- or 3-line tabular monospace stack used automatically when Strip 2 narrows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn telemetry_numbers_stack(
    ui: &mut egui::Ui,
    pal: UiPalette,
    top_label: &str,
    top_value: &str,
    top_ratio: f32,
    mid_label: Option<&str>,
    mid_value: Option<&str>,
    mid_llm_mib: Option<u64>,
    bot_label: Option<&str>,
    bot_value: Option<&str>,
    bot_shared_mib: Option<u64>,
    width: f32,
    hover_text: &str,
) {
    let top_col = ratio_semantic_color(top_ratio.clamp(0.0, 1.0), pal.is_light);
    let mid_col = llm_vram_color(mid_llm_mib.unwrap_or(0), pal.is_light, pal.muted);
    let bot_col = match bot_shared_mib {
        Some(m) if m >= 1536 => {
            if pal.is_light {
                egui::Color32::from_rgb(185, 28, 28)
            } else {
                egui::Color32::from_rgb(244, 63, 94)
            }
        }
        Some(m) if m >= 512 => {
            if pal.is_light {
                egui::Color32::from_rgb(168, 98, 8)
            } else {
                egui::Color32::from_rgb(245, 158, 11)
            }
        }
        _ => pal.muted,
    };

    let row_cnt = 1
        + usize::from(mid_label.is_some() && mid_value.is_some())
        + usize::from(bot_label.is_some() && bot_value.is_some());
    let (h, font_sz, gap_y) = if row_cnt >= 3 {
        (36.0, 9.5, 0.0)
    } else {
        (28.0, 10.0, 1.0)
    };

    let resp = ui
        .allocate_ui_with_layout(
            egui::vec2(width, h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = gap_y;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(top_label).size(font_sz).color(pal.muted),
                        )
                        .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(top_value)
                                    .size(font_sz)
                                    .monospace()
                                    .color(top_col),
                            )
                            .selectable(false),
                        );
                    });
                });
                if let (Some(ml), Some(mv)) = (mid_label, mid_value) {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(ml).size(font_sz).color(pal.muted),
                            )
                            .selectable(false),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(mv)
                                        .size(font_sz)
                                        .monospace()
                                        .color(mid_col),
                                )
                                .selectable(false),
                            );
                        });
                    });
                }
                if let (Some(bl), Some(bv)) = (bot_label, bot_value) {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(bl).size(font_sz).color(pal.muted),
                            )
                            .selectable(false),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(bv)
                                        .size(font_sz)
                                        .monospace()
                                        .color(bot_col),
                                )
                                .selectable(false),
                            );
                        });
                    });
                }
            },
        )
        .response;

    if !hover_text.is_empty() {
        resp.on_hover_text(hover_text);
    }
}

pub(crate) fn format_tok_s(val: Option<f32>) -> String {
    match val {
        Some(v) if v >= 100.0 => format!("{v:.0} t/s"),
        Some(v) if v >= 0.05 => format!("{v:.1} t/s"),
        _ => "--".to_string(),
    }
}

/// Compact 2-line tabular monospace PP / TG speed readout placed beside a node's VRAM telemetry.
pub(crate) fn speed_telemetry_stack(
    ui: &mut egui::Ui,
    pal: UiPalette,
    snap: &crate::runtime::LiveSpeedSnapshot,
    node_label: &str,
) {
    use crate::runtime::InferencePhase;

    let pp_txt = format_tok_s(snap.pp_tok_s);
    let tg_txt = format_tok_s(snap.tg_tok_s);
    let active_emerald = if pal.is_light {
        egui::Color32::from_rgb(14, 124, 78)
    } else {
        egui::Color32::from_rgb(52, 211, 153)
    };
    let pp_col = if snap.phase == InferencePhase::Prefilling {
        pal.accent
    } else if snap.pp_tok_s.is_some() {
        pal.text
    } else {
        pal.muted
    };
    let tg_col = if snap.phase == InferencePhase::Generating {
        active_emerald
    } else if snap.tg_tok_s.is_some() {
        pal.text
    } else {
        pal.muted
    };

    let mut tip = format!("{node_label} Speed — State: {}", snap.phase.label());
    if let Some(pp) = snap.pp_tok_s {
        if let Some(pt) = snap.prompt_tokens {
            tip.push_str(&format!("\nPrefill (PP): {pp:.1} tok/s ({pt} tok)"));
        } else {
            tip.push_str(&format!("\nPrefill (PP): {pp:.1} tok/s"));
        }
    } else {
        tip.push_str("\nPrefill (PP): waiting for first prompt");
    }
    if let Some(tg) = snap.tg_tok_s {
        if let Some(gt) = snap.gen_tokens {
            tip.push_str(&format!("\nGenerate (TG): {tg:.1} tok/s ({gt} tok)"));
        } else {
            tip.push_str(&format!("\nGenerate (TG): {tg:.1} tok/s"));
        }
    } else {
        tip.push_str("\nGenerate (TG): waiting for decode");
    }
    if !snap.active_model.is_empty() {
        tip.push_str(&format!("\nModel: {}", snap.active_model));
    }
    if snap.phase == InferencePhase::Idle && (snap.pp_tok_s.is_some() || snap.tg_tok_s.is_some()) {
        tip.push_str("\n(Showing locked last-turn speeds until next prompt)");
    }

    let width = 88.0;
    let resp = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 28.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    let lbl_col = if snap.phase == InferencePhase::Prefilling {
                        pal.accent
                    } else {
                        pal.muted
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new("PP").size(10.0).color(lbl_col))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&pp_txt)
                                    .size(10.0)
                                    .monospace()
                                    .color(pp_col),
                            )
                            .selectable(false),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    let lbl_col = if snap.phase == InferencePhase::Generating {
                        active_emerald
                    } else {
                        pal.muted
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new("TG").size(10.0).color(lbl_col))
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&tg_txt)
                                    .size(10.0)
                                    .monospace()
                                    .color(tg_col),
                            )
                            .selectable(false),
                        );
                    });
                });
            },
        )
        .response;

    resp.on_hover_text(tip);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_ring_buffer_caps_and_clamps_samples() {
        let mut buf = Vec::new();
        for i in 0..30 {
            push_telemetry_sample(&mut buf, (i as f32) * 0.1 - 0.5, 24);
        }
        assert_eq!(buf.len(), 24);
        assert!(buf.iter().all(|&v| (0.0..=1.0).contains(&v)));
        assert_eq!(*buf.last().unwrap(), 1.0);
    }

    #[test]
    fn telemetry_density_degrades_and_restores_with_hysteresis() {
        // Starts Full; narrows below bars_needed -> NumbersOnly
        let d1 = resolve_telemetry_density(700.0, TelemetryDensity::Full, 780.0, 820.0, true);
        assert_eq!(d1, TelemetryDensity::NumbersOnly);

        // Inside hysteresis band (790 < 780 + 24) stays NumbersOnly
        let d2 = resolve_telemetry_density(790.0, TelemetryDensity::NumbersOnly, 780.0, 820.0, true);
        assert_eq!(d2, TelemetryDensity::NumbersOnly);

        // Opens past bars_needed + 24 (810 >= 804) -> restores bars (NoSparkline until full + 24)
        let d3 = resolve_telemetry_density(810.0, TelemetryDensity::NumbersOnly, 780.0, 820.0, true);
        assert_eq!(d3, TelemetryDensity::NoSparkline);

        // Opens past full + 24 (850 >= 844) -> Full with sparkline restored
        let d4 = resolve_telemetry_density(850.0, TelemetryDensity::NoSparkline, 780.0, 820.0, true);
        assert_eq!(d4, TelemetryDensity::Full);
    }
}
