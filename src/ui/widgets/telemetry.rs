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
}
