use crate::ui::fonts::semibold_family;
use crate::ui::theme::UiPalette;
use eframe::egui;

fn paint_property_label(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(11.0),
            color: pal.text,
            ..Default::default()
        },
    );
    if let Some(flag) = flag_hint
        && !flag.is_empty()
    {
        let chip_bg = if pal.is_oled {
            egui::Color32::TRANSPARENT
        } else if pal.is_light {
            egui::Color32::from_rgba_unmultiplied(31, 29, 26, 13)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11)
        };
        let chip_fg = egui::Color32::from_rgba_unmultiplied(
            pal.muted.r(),
            pal.muted.g(),
            pal.muted.b(),
            if pal.is_light { 195 } else { 175 },
        );
        job.append(
            "  ",
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(9.0),
                color: pal.muted,
                ..Default::default()
            },
        );
        job.append(
            &format!(" {flag} "),
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::monospace(9.2),
                color: chip_fg,
                background: chip_bg,
                ..Default::default()
            },
        );
    }
    let resp = ui.add(egui::Label::new(job).truncate().selectable(false));
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip);
    }
}

fn paint_property_row_chrome(ui: &mut egui::Ui, pal: UiPalette, row_rect: egui::Rect) {
    let hovered = ui.rect_contains_pointer(row_rect);
    if hovered && !pal.is_oled {
        let wash = egui::Color32::from_rgba_unmultiplied(
            pal.row_hover.r(),
            pal.row_hover.g(),
            pal.row_hover.b(),
            if pal.is_light { 120 } else { 95 },
        );
        ui.painter()
            .rect_filled(row_rect.expand2(egui::vec2(2.0, 1.0)), egui::CornerRadius::same(5), wash);
    }
    let hair = if pal.is_oled {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    } else if pal.is_light {
        egui::Color32::from_rgba_unmultiplied(31, 29, 26, 16)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11)
    };
    let y = row_rect.bottom() + 1.5;
    ui.painter().line_segment(
        [
            egui::pos2(row_rect.left() + 4.0, y),
            egui::pos2(row_rect.right() - 4.0, y),
        ],
        egui::Stroke::new(0.8, hair),
    );
}

thread_local! {
    static INSPECTOR_SEARCH_STATE: std::cell::RefCell<(String, usize)> =
        const { std::cell::RefCell::new((String::new(), 0)) };
}

pub(crate) fn set_inspector_search_query(_ctx: &egui::Context, query: &str) {
    let q = query.trim().to_ascii_lowercase();
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        st.0 = q;
        st.1 = 0;
    });
}

pub(crate) fn clear_inspector_search_query(_ctx: &egui::Context) -> usize {
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        let hits = st.1;
        st.0.clear();
        st.1 = 0;
        hits
    })
}

pub(crate) fn active_inspector_search_query(_ctx: &egui::Context) -> String {
    INSPECTOR_SEARCH_STATE.with_borrow(|st| st.0.clone())
}

pub(crate) fn record_inspector_search_hit(_ctx: &egui::Context) {
    INSPECTOR_SEARCH_STATE.with_borrow_mut(|st| {
        st.1 += 1;
    });
}

pub(crate) fn matches_inspector_search_text(
    query: &str,
    label: &str,
    flag_hint: Option<&str>,
    extra_terms: &[&str],
    tooltip: &str,
) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lbl_l = label.to_ascii_lowercase();
    let flag_l = flag_hint.unwrap_or("").to_ascii_lowercase();
    let tip_l = tooltip.to_ascii_lowercase();
    let extras_l: Vec<String> = extra_terms.iter().map(|s| s.to_ascii_lowercase()).collect();
    trimmed.split_whitespace().all(|tok| {
        lbl_l.contains(tok)
            || flag_l.contains(tok)
            || tip_l.contains(tok)
            || extras_l.iter().any(|e| e.contains(tok))
    })
}

pub(crate) fn property_row_unfiltered(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.43).clamp(135.0, (total_w * 0.50).max(240.0));
    let resp = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                paint_property_label(ui, pal, label, flag_hint, tooltip);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui);
        });
    });
    paint_property_row_chrome(ui, pal, resp.response.rect);
}

pub(crate) fn property_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let q = active_inspector_search_query(ui.ctx());
    if !q.is_empty() {
        if !matches_inspector_search_text(&q, label, flag_hint, &[], tooltip) {
            return;
        }
        record_inspector_search_hit(ui.ctx());
    }
    property_row_unfiltered(ui, pal, label, flag_hint, tooltip, add_control);
}

/// WinUI 3 Fluent setting row (Title + muted subtitle on the left, control on the right).
pub(crate) fn fluent_setting_row(
    ui: &mut egui::Ui,
    pal: UiPalette,
    title: &str,
    subtitle: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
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
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_control(ui);
        });
    });
}


pub(crate) fn property_row_wide(
    ui: &mut egui::Ui,
    pal: UiPalette,
    label: &str,
    flag_hint: Option<&str>,
    tooltip: &str,
    add_controls: impl FnOnce(&mut egui::Ui),
) {
    let q = active_inspector_search_query(ui.ctx());
    if !q.is_empty() {
        if !matches_inspector_search_text(&q, label, flag_hint, &[], tooltip) {
            return;
        }
        record_inspector_search_hit(ui.ctx());
    }
    let total_w = ui.available_width().max(240.0);
    let label_w = (total_w * 0.31).clamp(125.0, (total_w * 0.40).max(210.0));
    let resp = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                paint_property_label(ui, pal, label, flag_hint, tooltip);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add_controls(ui);
        });
    });
    paint_property_row_chrome(ui, pal, resp.response.rect);
}

