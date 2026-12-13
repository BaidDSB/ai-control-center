//! MODULE: src/ui/views/inspector_schema.rs
//! OWNS: Declarative Simple Mode engine section/option renderer for all 8 TOML engine schemas.
//! DEPENDS_ON: config::ModelProfile, eframe::egui, gguf::ModelCapabilities, schema, ui::kit
//! INVARIANTS: Honors `requires_model_cap` and `required_probed_flag` unless `show_all` is enabled.
//! TESTS: tests/arch_guards.rs

use crate::config::ModelProfile;
use crate::gguf::{ModelCapabilities, ReasoningKind};
use crate::schema::{EngineOption, EngineSchema, OptionKind, rustingstrata_kv_is_separate};
use crate::ui::kit::{
    Palette, capsule_switch, matches_filter, property_row, section_disclosure, segmented_control,
};
use eframe::egui::{self, RichText, Ui};
use std::collections::HashSet;

pub(super) struct SchemaViewCtx<'a> {
    pub schema: &'a EngineSchema,
    pub caps: &'a ModelCapabilities,
    pub probed_flags: &'a HashSet<String>,
    pub filter_q: &'a str,
    pub show_all: bool,
}

/// Renders all declarative engine sections for `prof` according to `ctx.schema`.
pub(super) fn draw_declarative_sections(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    ctx: &SchemaViewCtx<'_>,
) {
    let schema = ctx.schema;
    if schema.schema_id == "llama_cpp" {
        draw_llama_reasoning_card(ui, pal, prof, ctx);
    }

    if schema.schema_id == "rustingstrata" {
        draw_rustingstrata_kv_mode(ui, pal, prof);
    }

    let rs_split = schema.schema_id == "rustingstrata"
        && rustingstrata_kv_is_separate(&prof.engine_opts);

    for (s_idx, sec) in schema.sections.iter().enumerate() {
        let visible_opts: Vec<&EngineOption> = sec
            .options
            .iter()
            .filter(|opt| {
                if opt.key == "kv_mode" {
                    return false;
                }
                if schema.supports_rpc && opt.cli_flag.trim() == "--rpc" {
                    return false;
                }
                if schema.schema_id == "rustingstrata" {
                    if rs_split && opt.key == "kv" {
                        return false;
                    }
                    if !rs_split && matches!(opt.key.as_str(), "kv_k" | "kv_v") {
                        return false;
                    }
                }
                if schema.schema_id == "llama_cpp"
                    && opt.key == "reasoning_effort"
                    && prof.reasoning_family == "effort3"
                {
                    return false;
                }
                if !ctx.show_all {
                    if !EngineSchema::is_option_probed_visible(opt, ctx.probed_flags) {
                        return false;
                    }
                    if let Some(req) = opt.cap_req()
                        && !ctx.caps.supports(req)
                    {
                        return false;
                    }
                }
                matches_filter(
                    ctx.filter_q,
                    &[&sec.title, &opt.label, &opt.cli_flag, &opt.tooltip],
                )
            })
            .collect();

        if visible_opts.is_empty() {
            continue;
        }

        let modified_cnt = visible_opts
            .iter()
            .filter(|o| {
                prof.engine_opts
                    .get(&o.key)
                    .is_some_and(|v| !o.is_default_value(v))
            })
            .count();
        let badge = (modified_cnt > 0).then(|| format!("{modified_cnt} set"));
        let salt = format!("eng_sec_{}_{s_idx}", schema.schema_id);
        let default_open = sec.default_open || !ctx.filter_q.trim().is_empty();

        section_disclosure(
            ui,
            pal,
            &salt,
            &sec.title,
            badge.as_deref(),
            default_open,
            |ui| {
                for opt in &visible_opts {
                    draw_option_row(ui, pal, prof, opt, ctx.caps);
                }
            },
        );
        ui.add_space(4.0);
    }
}

fn draw_llama_reasoning_card(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    ctx: &SchemaViewCtx<'_>,
) {
    if !ctx.show_all && ctx.caps.known && ctx.caps.reasoning == ReasoningKind::None {
        return;
    }
    if !matches_filter(
        ctx.filter_q,
        &["reasoning", "thinking", "enable_thinking", "reasoning_effort"],
    ) {
        return;
    }

    section_disclosure(ui, pal, "llama_reasoning_sec", "Reasoning & Thinking", None, true, |ui| {
        property_row(
            ui,
            pal,
            "Reasoning Family",
            "Controls how thinking/reasoning flags are emitted for llama.cpp.",
            "[Quality]",
            |ui| {
                let mut fam = match prof.reasoning_family.as_str() {
                    "binary" => 1u8,
                    "effort3" => 2u8,
                    _ => 0u8,
                };
                if segmented_control(ui, pal, &mut fam, &[(0, "None"), (1, "Binary"), (2, "Effort")]) {
                    prof.reasoning_family = match fam {
                        1 => "binary".to_string(),
                        2 => "effort3".to_string(),
                        _ => "none".to_string(),
                    };
                }
            },
        );

        if prof.reasoning_family == "binary" {
            property_row(ui, pal, "Thinking Mode", "Emits enable_thinking true/false.", "", |ui| {
                let mut on = prof.reasoning_mode.eq_ignore_ascii_case("on")
                    || prof.reasoning_mode.eq_ignore_ascii_case("true");
                if capsule_switch(ui, pal, &mut on).changed() {
                    prof.reasoning_mode = if on { "on".to_string() } else { "off".to_string() };
                }
            });
        } else if prof.reasoning_family == "effort3" {
            let choices = ctx.caps.narrowed_effort_choices().unwrap_or_else(|| {
                vec![
                    "off".to_string(),
                    "low".to_string(),
                    "medium".to_string(),
                    "high".to_string(),
                    "xhigh".to_string(),
                ]
            });
            property_row(ui, pal, "Effort Level", "Emits --reasoning-effort <level>.", "", |ui| {
                egui::ComboBox::from_id_salt("llama_effort_combo")
                    .selected_text(&prof.reasoning_mode)
                    .show_ui(ui, |ui| {
                        for c in &choices {
                            if c == "default" {
                                continue;
                            }
                            ui.selectable_value(&mut prof.reasoning_mode, c.clone(), c);
                        }
                    });
            });
        }
    });
    ui.add_space(4.0);
}

fn draw_rustingstrata_kv_mode(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile) {
    let mut split = rustingstrata_kv_is_separate(&prof.engine_opts);
    property_row(
        ui,
        pal,
        "KV Cache Mode",
        "Unified emits --kv; Separate emits independent --k and --v types.",
        "[VRAM]",
        |ui| {
            if segmented_control(ui, pal, &mut split, &[(false, "Unified"), (true, "Separate")]) {
                prof.engine_opts.insert(
                    "kv_mode".to_string(),
                    if split { "separate" } else { "unified" }.to_string(),
                );
            }
        },
    );
    ui.add_space(4.0);
}

fn draw_option_row(
    ui: &mut Ui,
    pal: &Palette,
    prof: &mut ModelProfile,
    opt: &EngineOption,
    caps: &ModelCapabilities,
) {
    let cur = prof
        .engine_opts
        .get(&opt.key)
        .cloned()
        .unwrap_or_else(|| opt.default.clone());

    property_row(ui, pal, &opt.label, &opt.tooltip, &opt.hint_tag, |ui| {
        match opt.option_kind() {
            OptionKind::Bool => {
                let mut val = cur.trim().eq_ignore_ascii_case("true");
                if capsule_switch(ui, pal, &mut val).changed() {
                    write_opt(prof, opt, if val { "true" } else { "false" });
                }
            }
            OptionKind::Int => {
                let mut val = cur.trim().parse::<i64>().unwrap_or(0);
                let min = opt.min.unwrap_or(-1.0) as i64;
                let max = opt.max.unwrap_or(1_000_000.0) as i64;
                let dv = egui::DragValue::new(&mut val).range(min..=max).speed(1);
                if ui.add(dv).changed() {
                    write_opt(prof, opt, &val.to_string());
                }
            }
            OptionKind::Float => {
                let mut val = cur.trim().parse::<f64>().unwrap_or(0.0);
                let min = opt.min.unwrap_or(-1.0);
                let max = opt.max.unwrap_or(1000.0);
                let step = opt.step.unwrap_or(0.05);
                let dv = egui::DragValue::new(&mut val)
                    .range(min..=max)
                    .speed(step)
                    .max_decimals(2);
                if ui.add(dv).changed() {
                    write_opt(prof, opt, &format!("{val:.2}"));
                }
            }
            OptionKind::Select => {
                let choices = if opt.key == "reasoning_effort" {
                    caps.narrowed_effort_choices()
                        .unwrap_or_else(|| opt.options.clone())
                } else {
                    opt.options.clone()
                };
                let mut sel = cur.clone();
                egui::ComboBox::from_id_salt(("opt_sel", &opt.key))
                    .selected_text(RichText::new(&sel).size(12.0))
                    .show_ui(ui, |ui| {
                        for item in &choices {
                            if ui.selectable_value(&mut sel, item.clone(), item).changed() {
                                write_opt(prof, opt, &sel);
                            }
                        }
                    });
            }
            OptionKind::Text => {
                let mut txt = cur.clone();
                let mut te = egui::TextEdit::singleline(&mut txt).desired_width(160.0);
                if !opt.placeholder.is_empty() {
                    te = te.hint_text(&opt.placeholder);
                }
                if ui.add(te).changed() {
                    write_opt(prof, opt, &txt);
                }
            }
        }
    });
}

fn write_opt(prof: &mut ModelProfile, opt: &EngineOption, new_val: &str) {
    if opt.omit_default && opt.is_default_value(new_val) {
        prof.engine_opts.remove(&opt.key);
    } else {
        prof.engine_opts.insert(opt.key.clone(), new_val.to_string());
    }
}