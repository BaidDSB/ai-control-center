//! MODULE: src/ui/kit/telemetry.rs
//! OWNS: Exact v1.9.0 dual Total/LLM thin VRAM bars, Shared meter, compact numbers, PP/TG & Apple VRAM bar.
//! DEPENDS_ON: eframe::egui, gguf::VramEstimate, ui::kit::{cards, fonts, theme}
//! INVARIANTS: Single-line truncated labels never wrap onto bars or collide with right-aligned values.
//! TESTS: tests/ui_kit_tests.rs

use super::cards::{pill_badge, recessed_card_frame};
use super::fonts::semibold_family;
use super::theme::Palette;
use crate::gguf::VramEstimate;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::collections::VecDeque;

pub struct TelemetryMeterSpec<'a> {
    pub label: &'a str,
    pub value_text: &'a str,
    pub fill_ratio: f32,
    pub secondary_ratio: Option<f32>,
    pub fill_color: Color32,
    pub secondary_color: Color32,
    pub width: f32,
    pub tooltip: &'a str,
}

fn bar_ratio_color(ratio: f32) -> Color32 {
    if ratio >= 0.90 {
        Color32::from_rgb(244, 63, 94)
    } else if ratio >= 0.72 {
        Color32::from_rgb(245, 158, 11)
    } else {
        Color32::from_rgb(16, 185, 129)
    }
}

/// Draws a single-line `label .... value` row where value sits flush-right and label truncates cleanly.
fn paint_kv_row(ui: &mut Ui, width: f32, label: &str, lbl_col: Color32, val: &str, val_col: Color32, size: f32) {
    ui.allocate_ui_with_layout(Vec2::new(width, size + 3.0), Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add(egui::Label::new(RichText::new(val).size(size).monospace().color(val_col)).selectable(false));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(label).size(size).color(lbl_col)).truncate().selectable(false));
        });
    });
}

fn paint_thin_bar(ui: &mut Ui, pal: &Palette, rect: Rect, ratio: f32, col: Color32, force_min: bool) {
    let track = if pal.is_oled { Color32::BLACK } else { pal.bg_recessed };
    ui.painter().rect_filled(rect, CornerRadius::same(2), track);
    ui.painter().rect_stroke(rect, CornerRadius::same(2), Stroke::new(0.8, pal.item_border), StrokeKind::Inside);
    let inner_w = (rect.width() - 2.0).max(0.0);
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_w = if force_min || clamped > 0.01 { (inner_w * clamped).max(3.0) } else { 0.0 };
    if fill_w > 0.0 {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.top() + 0.8),
            Vec2::new(fill_w.min(inner_w), (rect.height() - 1.6).max(2.0)),
        );
        ui.painter().rect_filled(r, CornerRadius::same(2), col);
    }
}

fn paint_sparkline_in(ui: &mut Ui, pal: &Palette, rect: Rect, samples: &VecDeque<f32>, col: Color32, with_mesh: bool) {
    ui.painter().rect_filled(rect, CornerRadius::same(3), pal.bg_recessed);
    ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, pal.item_border), StrokeKind::Inside);
    if samples.len() < 2 { return; }
    let n = (samples.len() - 1) as f32;
    let base_y = rect.bottom() - 1.0;
    let pts: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(idx, &v)| {
            let x = rect.left() + 1.5 + (idx as f32 / n) * (rect.width() - 3.0);
            let y = base_y - v.clamp(0.0, 1.0) * (rect.height() - 2.5);
            Pos2::new(x, y)
        })
        .collect();
    if with_mesh {
        let mut mesh = Mesh::default();
        let top = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), if pal.is_light { 72 } else { 88 });
        let bot = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 4);
        for (i, p) in pts.iter().enumerate() {
            let ti = mesh.vertices.len() as u32;
            mesh.colored_vertex(*p, top);
            mesh.colored_vertex(Pos2::new(p.x, base_y), bot);
            if i > 0 {
                mesh.add_triangle(ti - 2, ti - 1, ti);
                mesh.add_triangle(ti - 1, ti + 1, ti);
            }
        }
        ui.painter().add(Shape::mesh(mesh));
    }
    let last = pts.last().copied();
    ui.painter().add(Shape::line(pts, Stroke::new(1.4, col)));
    if with_mesh && let Some(lp) = last {
        ui.painter().circle_filled(lp, 2.0, col);
    }
}

/// Exact v1.9.0 dual-bar VRAM meter: thin color-changing Total VRAM bar on top + cyan LLM bar below.
#[allow(clippy::too_many_arguments)]
pub fn dual_vram_meter(
    ui: &mut Ui, pal: &Palette, total_label: &str, total_value: &str, total_ratio: f32,
    llm_value: &str, llm_ratio: f32, llm_mib: u64, width: f32,
    history: Option<&VecDeque<f32>>, hover_text: &str,
) {
    let tot_col = bar_ratio_color(total_ratio.clamp(0.0, 1.0));
    let llm_col = if pal.is_light { Color32::from_rgb(8, 145, 178) } else { Color32::from_rgb(34, 211, 238) };
    let llm_txt = if llm_mib == 0 { pal.text_muted } else { llm_col };
    let has_spark = history.is_some_and(|h| h.len() >= 2);
    let total_h = if has_spark { 41.0 } else { 37.0 };

    let resp = ui
        .allocate_ui_with_layout(Vec2::new(width, total_h), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            paint_kv_row(ui, width, total_label, pal.text_muted, total_value, pal.text_primary, 9.8);
            let (rect1, _) = ui.allocate_exact_size(Vec2::new(width, if has_spark { 8.0 } else { 4.5 }), Sense::hover());
            if ui.is_rect_visible(rect1) {
                if let Some(samples) = history.filter(|h| h.len() >= 2) {
                    paint_sparkline_in(ui, pal, rect1, samples, tot_col, false);
                } else {
                    paint_thin_bar(ui, pal, rect1, total_ratio, tot_col, false);
                }
            }
            paint_kv_row(ui, width, "LLM", pal.text_muted, llm_value, llm_txt, 9.5);
            let (rect2, _) = ui.allocate_exact_size(Vec2::new(width, 4.5), Sense::hover());
            if ui.is_rect_visible(rect2) {
                paint_thin_bar(ui, pal, rect2, llm_ratio, llm_col, llm_mib > 0);
            }
        })
        .response;
    if !hover_text.is_empty() { resp.on_hover_text(hover_text); }
}

/// Exact v1.9.0 single thin telemetry bar (Shared GPU / extra GPU) with optional gradient sparkline.
#[allow(clippy::too_many_arguments)]
pub fn telemetry_meter(
    ui: &mut Ui, pal: &Palette, label: &str, value_text: &str, ratio: f32,
    width: f32, history: Option<&VecDeque<f32>>, hover_text: &str,
) {
    let col = bar_ratio_color(ratio.clamp(0.0, 1.0));
    let has_spark = history.is_some_and(|h| h.len() >= 2);
    let resp = ui
        .allocate_ui_with_layout(Vec2::new(width, 28.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            paint_kv_row(ui, width, label, pal.text_muted, value_text, pal.text_primary, 10.2);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, if has_spark { 12.0 } else { 6.0 }), Sense::hover());
            if ui.is_rect_visible(rect) {
                if let Some(samples) = history.filter(|h| h.len() >= 2) {
                    paint_sparkline_in(ui, pal, rect, samples, col, true);
                } else {
                    paint_thin_bar(ui, pal, rect, ratio, col, false);
                }
            }
        })
        .response;
    if !hover_text.is_empty() { resp.on_hover_text(hover_text); }
}

/// Compact 2- or 3-row tabular monospace stack used when Strip 2 narrows (`Bars -> Numbers`).
#[allow(clippy::too_many_arguments)]
pub fn telemetry_numbers_stack(
    ui: &mut Ui, pal: &Palette, total_label: &str, total_val: &str,
    total_ratio: f32, llm_val: &str, llm_mib: u64, shared_val: Option<&str>, hover_text: &str,
) {
    let tot_col = bar_ratio_color(total_ratio.clamp(0.0, 1.0));
    let llm_col = if pal.is_light { Color32::from_rgb(8, 145, 178) } else { Color32::from_rgb(34, 211, 238) };
    let w = 136.0;
    let h = if shared_val.is_some() { 38.0 } else { 26.0 };
    let resp = ui
        .allocate_ui_with_layout(Vec2::new(w, h), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 0.5;
            paint_kv_row(ui, w, total_label, pal.text_muted, total_val, tot_col, 9.5);
            paint_kv_row(ui, w, "LLM", pal.text_muted, llm_val, if llm_mib > 0 { llm_col } else { pal.text_muted }, 9.5);
            if let Some(sh) = shared_val {
                paint_kv_row(ui, w, "Shd", pal.text_muted, sh, pal.text_primary, 9.5);
            }
        })
        .response;
    if !hover_text.is_empty() { resp.on_hover_text(hover_text); }
}

pub fn format_tok_s(val: Option<f64>) -> String {
    match val {
        Some(v) if v >= 100.0 => format!("{v:.0} t/s"),
        Some(v) if v >= 0.05 => format!("{v:.1} t/s"),
        _ => "--".to_string(),
    }
}

pub fn speed_telemetry_stack(
    ui: &mut Ui, pal: &Palette, pp_tps: Option<f64>, tg_tps: Option<f64>, active: bool, node_label: &str,
) {
    let pp_txt = format_tok_s(pp_tps);
    let tg_txt = format_tok_s(tg_tps);
    let emerald = if pal.is_light { Color32::from_rgb(14, 124, 78) } else { Color32::from_rgb(52, 211, 153) };
    let pp_col = if active && pp_tps.is_some() { pal.accent } else if pp_tps.is_some() { pal.text_primary } else { pal.text_muted };
    let tg_col = if active && tg_tps.is_some() { emerald } else if tg_tps.is_some() { pal.text_primary } else { pal.text_muted };
    let tip = format!("{node_label} Speed\nPrefill (PP): {pp_txt}\nGenerate (TG): {tg_txt}\n(Locks last-turn speeds until next prompt)");
    let resp = ui
        .allocate_ui_with_layout(Vec2::new(88.0, 28.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            paint_kv_row(ui, 88.0, "PP", pal.text_muted, &pp_txt, pp_col, 10.0);
            paint_kv_row(ui, 88.0, "TG", if active { emerald } else { pal.text_muted }, &tg_txt, tg_col, 10.0);
        })
        .response;
    resp.on_hover_text(tip);
}

pub fn telemetry_meter_bar(ui: &mut Ui, pal: &Palette, spec: &TelemetryMeterSpec<'_>) {
    telemetry_meter(ui, pal, spec.label, spec.value_text, spec.fill_ratio, spec.width, None, spec.tooltip);
}

pub fn mini_sparkline(ui: &mut Ui, pal: &Palette, samples: &VecDeque<f32>, color: Color32, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_sparkline_in(ui, pal, rect, samples, color, true);
}

pub fn speed_readout_pill(ui: &mut Ui, pal: &Palette, pp_tps: Option<f64>, tg_tps: Option<f64>, active: bool) {
    speed_telemetry_stack(ui, pal, pp_tps, tg_tps, active, "Primary");
}

pub fn vram_budget_bar(ui: &mut Ui, pal: &Palette, est: &VramEstimate, gpu_total_gb: f64) {
    let valid_cap = (gpu_total_gb > 0.1).then_some(gpu_total_gb);
    let denom = valid_cap.map(|c| est.total_vram_gb.max(c)).unwrap_or_else(|| est.total_vram_gb.max(1.0));
    let approx = if est.kv_is_approx { "~" } else { "" };
    let (fit_tag, fit_col) = match valid_cap {
        Some(c) if est.total_vram_gb / c > 0.98 => (format!("Exceeds {c:.1} GB VRAM"), pal.danger),
        Some(c) if est.total_vram_gb / c > 0.85 => (format!("Tight on {c:.1} GB GPU"), pal.warning),
        Some(c) => (format!("Fits {c:.1} GB GPU"), pal.success),
        None => (String::new(), pal.text_primary),
    };
    let (col_w, col_kv, col_oh) = (pal.accent, Color32::from_rgb(6, 182, 212), Color32::from_rgb(245, 158, 11));

    recessed_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(RichText::new(format!("Est. VRAM  {approx}{:.1} GB", est.total_vram_gb)).size(11.5).family(semibold_family()).color(fit_col)).selectable(false));
            if est.ram_offload_gb >= 0.05 {
                pill_badge(ui, pal, &format!("RAM {:.1} GB", est.ram_offload_gb), Color32::from_rgb(168, 85, 247));
            }
            if !fit_tag.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { pill_badge(ui, pal, &fit_tag, fit_col); });
            }
        });
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(120.0), 10.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().rect_filled(rect, CornerRadius::same(5), if pal.is_oled { Color32::BLACK } else { pal.bg_card });
            ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, pal.item_border), StrokeKind::Inside);
            let (mut x, max_x, usable) = (rect.left() + 1.5, rect.right() - 1.5, (rect.width() - 3.0).max(1.0));
            for &(gb, col) in &[(est.weights_vram_gb, col_w), (est.kv_vram_gb, col_kv), (est.overhead_gb, col_oh)] {
                if gb <= 0.0 || x >= max_x { continue; }
                let sw = ((gb / denom) as f32 * usable - 1.5).clamp(3.0, (max_x - x).max(0.0));
                ui.painter().rect_filled(Rect::from_min_max(Pos2::new(x, rect.top() + 1.5), Pos2::new((x + sw).min(max_x), rect.bottom() - 1.5)), CornerRadius::same(3), col);
                x = (x + sw + 1.5).min(max_x);
            }
            if let Some(c) = valid_cap && est.total_vram_gb > c + 0.05 {
                let tx = rect.left() + 1.5 + ((c / denom) as f32 * usable);
                let tc = if pal.is_light { Color32::from_rgb(31, 29, 26) } else { Color32::WHITE };
                ui.painter().line_segment([Pos2::new(tx, rect.top() - 1.0), Pos2::new(tx, rect.bottom() + 1.0)], Stroke::new(1.6, tc));
            }
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for &(lbl, val, col) in &[("Weights", est.weights_vram_gb, col_w), ("KV Cache", est.kv_vram_gb, col_kv), ("Compute Buf", est.overhead_gb, col_oh)] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (dr, _) = ui.allocate_exact_size(Vec2::new(7.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.0, col);
                    ui.add(egui::Label::new(RichText::new(format!("{lbl} {val:.1} GB")).size(9.8).monospace().color(pal.text_muted)).selectable(false));
                });
            }
        });
    });
}