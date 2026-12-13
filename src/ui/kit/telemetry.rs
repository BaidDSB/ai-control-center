//! MODULE: src/ui/kit/telemetry.rs
//! OWNS: Dual Total/LLM filled telemetry bars, 60s sparklines, Apple-Storage VRAM bar & speed pill.
//! DEPENDS_ON: eframe::egui, gguf::VramEstimate, ui::kit::theme::Palette
//! INVARIANTS: Handles 0 total VRAM cleanly without divide-by-zero or NaN coordinates.
//! TESTS: tests/ui_kit_tests.rs

use super::theme::Palette;
use crate::gguf::VramEstimate;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::collections::VecDeque;

/// Display parameters for one compact filled telemetry bar (`VRAM`, `LLM`, `Shared`, `Remote`).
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

/// Renders a sleek filled telemetry meter bar with optional nested LLM segment and hover tooltip.
pub fn telemetry_meter_bar(ui: &mut Ui, pal: &Palette, spec: &TelemetryMeterSpec<'_>) {
    let height = 22.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(spec.width, height), Sense::hover());

    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        pal.bg_recessed,
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(1.0);
    let r1 = spec.fill_ratio.clamp(0.0, 1.0);
    if r1 > 0.005 {
        let w = (inner.width() * r1).max(3.0);
        let fill_rect = Rect::from_min_size(inner.min, Vec2::new(w, inner.height()));
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(4), spec.fill_color.gamma_multiply(0.32));
    }

    if let Some(sec_r) = spec.secondary_ratio {
        let r2 = sec_r.clamp(0.0, r1.max(sec_r.clamp(0.0, 1.0)));
        if r2 > 0.005 {
            let w2 = (inner.width() * r2).max(3.0);
            let llm_rect = Rect::from_min_size(inner.min, Vec2::new(w2, inner.height()));
            ui.painter()
                .rect_filled(llm_rect, CornerRadius::same(4), spec.secondary_color.gamma_multiply(0.42));
        }
    }

    ui.painter().text(
        Pos2::new(rect.left() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        spec.label,
        egui::FontId::proportional(10.5),
        pal.text_secondary,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 6.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        spec.value_text,
        egui::FontId::monospace(10.5),
        pal.text_primary,
    );

    if !spec.tooltip.trim().is_empty() {
        resp.on_hover_text(spec.tooltip);
    }
}

/// Renders a 60-second history sparkline polyline with subtle translucent fill.
pub fn mini_sparkline(
    ui: &mut Ui,
    pal: &Palette,
    samples: &VecDeque<f32>,
    color: Color32,
    size: Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        pal.bg_recessed,
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    if samples.len() < 2 {
        return;
    }

    let inner = rect.shrink2(Vec2::new(2.0, 2.0));
    let n = samples.len();
    let dx = inner.width() / (n - 1) as f32;
    let mut pts = Vec::with_capacity(n);
    for (i, &val) in samples.iter().enumerate() {
        let x = inner.left() + dx * i as f32;
        let y = inner.bottom() - inner.height() * val.clamp(0.0, 1.0);
        pts.push(Pos2::new(x, y));
    }

    ui.painter().add(Shape::line(pts, Stroke::new(1.4, color)));
}

/// Segmented Apple-Storage-style pre-launch VRAM budget bar (Weights / KV / Overhead / RAM spill).
pub fn vram_budget_bar(ui: &mut Ui, pal: &Palette, est: &VramEstimate, gpu_total_gb: f64) {
    let cap_gb = if gpu_total_gb > 0.5 {
        gpu_total_gb
    } else {
        est.total_vram_gb.max(8.0)
    };
    let bar_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        pal.bg_recessed,
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(1.0);
    let mut cursor_x = inner.left();
    let segments = [
        (est.weights_vram_gb, pal.accent),
        (est.kv_vram_gb, pal.success),
        (est.overhead_gb, pal.warning),
    ];
    for (gb, col) in segments {
        if gb <= 0.01 || cursor_x >= inner.right() {
            continue;
        }
        let frac = (gb / cap_gb) as f32;
        let seg_w = (inner.width() * frac).min(inner.right() - cursor_x);
        let seg_r = Rect::from_min_size(Pos2::new(cursor_x, inner.top()), Vec2::new(seg_w, inner.height()));
        ui.painter().rect_filled(seg_r, CornerRadius::same(3), col);
        cursor_x += seg_w;
    }

    let overflow = gpu_total_gb > 0.5 && est.total_vram_gb > gpu_total_gb;
    let approx = if est.kv_is_approx { " (KV approx)" } else { "" };
    let tip = format!(
        "Est. VRAM: {:.2} / {:.1} GiB (Weights {:.2} + KV {:.2} + Runtime {:.2}){approx}\nRAM Offload: {:.2} GiB",
        est.total_vram_gb,
        cap_gb,
        est.weights_vram_gb,
        est.kv_vram_gb,
        est.overhead_gb,
        est.ram_offload_gb
    );
    resp.on_hover_text(tip);

    ui.horizontal_wrapped(|ui| {
        let total_col = if overflow { pal.danger } else { pal.text_primary };
        ui.label(
            RichText::new(format!("Est. {:.2} / {:.1} GiB VRAM", est.total_vram_gb, cap_gb))
                .size(11.0)
                .strong()
                .color(total_col),
        );
        if est.ram_offload_gb > 0.05 {
            ui.label(
                RichText::new(format!("+ {:.2} GiB RAM", est.ram_offload_gb))
                    .size(11.0)
                    .color(pal.info),
            );
        }
    });
}

/// Compact `PP / TG` inference throughput readout pill for local and Secondary Peer headers.
pub fn speed_readout_pill(
    ui: &mut Ui,
    pal: &Palette,
    pp_tps: Option<f64>,
    tg_tps: Option<f64>,
    active: bool,
) {
    if pp_tps.is_none() && tg_tps.is_none() {
        return;
    }
    let pp_s = pp_tps
        .map(|v| format!("PP {v:.0}"))
        .unwrap_or_else(|| "PP --".to_string());
    let tg_s = tg_tps
        .map(|v| format!("TG {v:.1}"))
        .unwrap_or_else(|| "TG --".to_string());
    let border = if active { pal.success } else { pal.border };

    Frame::new()
        .fill(pal.bg_recessed)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{pp_s} | {tg_s} t/s"))
                    .monospace()
                    .size(10.5)
                    .color(if active { pal.success } else { pal.text_secondary }),
            );
        });
}