//! MODULE: src/ui/kit/rows.rs
//! OWNS: Aligned 2-column inspector rows, Setup path picker rows (`rfd`), and search boxes.
//! DEPENDS_ON: eframe::egui, ui::kit::{cards, controls, dialogs, theme}
//! INVARIANTS: Stateless row helpers; filter matching is case-insensitive and empty-query transparent.
//! TESTS: tests/ui_kit_tests.rs

use super::cards::pill_badge;
use super::controls::{MiniIcon, mini_icon_button};
use super::dialogs::{pick_exe_file, pick_folder};
use super::theme::Palette;
use eframe::egui::{self, Color32, RichText, Ui};

/// Returns true when `query` is blank or every whitespace token matches at least one haystack.
pub fn matches_filter(query: &str, haystacks: &[&str]) -> bool {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let lowered: Vec<String> = haystacks.iter().map(|h| h.to_ascii_lowercase()).collect();
    tokens
        .iter()
        .all(|tok| lowered.iter().any(|h| h.contains(tok.as_str())))
}

/// Appends `(<cli_flag>)` to `label` unless the flag is empty or already present as a token.
pub fn format_label_with_flag(label: &str, cli_flag: &str) -> String {
    let f = cli_flag.trim();
    if f.is_empty() {
        return label.to_string();
    }
    let already = label
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '/' | ','))
        .any(|tok| tok.eq_ignore_ascii_case(f));
    if already {
        label.to_string()
    } else {
        format!("{label} ({f})")
    }
}

fn split_flag_suffix(label: &str) -> (&str, Option<&str>) {
    let trimmed = label.trim_end();
    if let Some(idx) = trimmed.rfind(" (") {
        let suffix = &trimmed[idx + 1..];
        if suffix.starts_with("(-") && suffix.ends_with(')') {
            return (&trimmed[..idx], Some(suffix));
        }
    }
    (label, None)
}

/// Renders an aligned 2-column property row: left label + optional `(--flag)` + hint badge, right control.
pub fn property_row(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    tooltip: &str,
    hint_tag: &str,
    add_control: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        let left_w = (ui.available_width() * 0.46).clamp(145.0, 290.0);
        let (base_lbl, flag_suffix) = split_flag_suffix(label);
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let lbl = ui.label(RichText::new(base_lbl).size(12.0).color(pal.text_primary));
                if !tooltip.trim().is_empty() {
                    lbl.on_hover_text(tooltip);
                }
                if let Some(flg) = flag_suffix {
                    let fl = ui.label(RichText::new(flg).size(10.5).monospace().color(pal.text_muted));
                    if !tooltip.trim().is_empty() {
                        fl.on_hover_text(tooltip);
                    }
                }
                if !hint_tag.trim().is_empty() {
                    let col = hint_tag_color(pal, hint_tag);
                    pill_badge(ui, pal, hint_tag, col);
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_control);
    });
}

fn hint_tag_color(pal: &Palette, tag: &str) -> Color32 {
    let lower = tag.to_ascii_lowercase();
    if lower.contains("vram") {
        pal.warning
    } else if lower.contains("speed") {
        pal.success
    } else if lower.contains("ram") {
        pal.info
    } else {
        pal.accent
    }
}

/// Renders a Setup path row with editable text field + native `rfd` browse button (`Pick...`).
/// Returns `true` if `value` was edited or replaced via dialog.
pub fn path_picker_row(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    value: &mut String,
    pick_dir: bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let lbl_w = 155.0;
        ui.allocate_ui_with_layout(
            egui::vec2(lbl_w, 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(pal.text_secondary));
            },
        );
        let edit_w = (ui.available_width() - 62.0).max(120.0);
        if ui
            .add(egui::TextEdit::singleline(value).desired_width(edit_w))
            .changed()
        {
            changed = true;
        }
        if ui.button("Pick...").clicked() {
            let picked = if pick_dir {
                pick_folder(label, Some(value.as_str()))
            } else {
                pick_exe_file(label, Some(value.as_str()))
            };
            if let Some(p) = picked {
                *value = p.to_string_lossy().into_owned();
                changed = true;
            }
        }
    });
    changed
}

/// Compact search input with placeholder text and a one-click clear icon when non-empty.
pub fn search_input_box(ui: &mut Ui, pal: &Palette, query: &mut String, placeholder: &str) {
    ui.horizontal(|ui| {
        let clear_w = if query.is_empty() { 0.0 } else { 28.0 };
        let w = (ui.available_width() - clear_w).max(90.0);
        ui.add(
            egui::TextEdit::singleline(query)
                .hint_text(placeholder)
                .desired_width(w),
        );
        if !query.is_empty()
            && mini_icon_button(ui, pal, MiniIcon::Close, "Clear search", false).clicked()
        {
            query.clear();
        }
    });
}