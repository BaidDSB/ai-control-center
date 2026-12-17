//! MODULE: src/ui/views/inspector_schema.rs
//! OWNS: Declarative Simple Mode engine section/option renderer for all 7 TOML engine schemas.
//! DEPENDS_ON: config::ModelProfile, eframe::egui, gguf::ModelCapabilities, schema, ui::kit
//! INVARIANTS: Honors `requires_model_cap`, `required_probed_flag`, and inline Unified/Separate KV modes.
//! TESTS: tests/arch_guards.rs

use crate::config::ModelProfile;
use crate::gguf::{ModelCapabilities, ReasoningKind};
use crate::schema::{EngineOption, EngineSchema, OptionKind, llama_kv_is_separate, rustingstrata_kv_is_separate};
use crate::ui::kit::{Palette, capsule_switch, format_label_with_flag, matches_filter, property_row, section_disclosure, segmented_control};
use eframe::egui::{self, RichText, Ui};
use std::collections::HashSet;

pub(super) struct SchemaViewCtx<'a> {
    pub schema: &'a EngineSchema,
    pub caps: &'a ModelCapabilities,
    pub probed_flags: &'a HashSet<String>,
    pub filter_q: &'a str,
    pub show_all: bool,
}

fn option_managed_elsewhere(schema: &EngineSchema, prof: &ModelProfile, opt: &EngineOption) -> bool {
    let id = schema.schema_id.as_str();
    let rs_split = id == "rustingstrata" && rustingstrata_kv_is_separate(&prof.engine_opts);
    let llama_uni = matches!(id, "llama_cpp" | "ik_llama") && !llama_kv_is_separate(&prof.engine_opts);
    (schema.supports_rpc && opt.cli_flag.trim() == "--rpc")
        || (matches!(id, "polystrata" | "strata")
            && matches!(opt.key.as_str(), "vision" | "vision_device" | "vision_max_tokens"))
        || (id == "rustingstrata"
            && ((rs_split && opt.key == "kv") || (!rs_split && matches!(opt.key.as_str(), "kv_k" | "kv_v"))))
        || (llama_uni && opt.key == "cache_type_v")
}

/// Renders all declarative engine sections for `prof` according to `ctx.schema`.
pub(super) fn draw_declarative_sections(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, ctx: &SchemaViewCtx<'_>) {
    let schema = ctx.schema;
    if schema.schema_id == "llama_cpp" {
        draw_llama_reasoning_card(ui, pal, prof, ctx);
    }
    let is_rs = schema.schema_id == "rustingstrata";
    let is_llama_kv = matches!(schema.schema_id.as_str(), "llama_cpp" | "ik_llama");

    for (s_idx, sec) in schema.sections.iter().enumerate() {
        let visible_opts: Vec<&EngineOption> = sec.options.iter().filter(|opt| {
            if (opt.key == "kv_mode" && !is_rs)
                || option_managed_elsewhere(schema, prof, opt)
                || (schema.schema_id == "llama_cpp" && opt.key == "reasoning_effort" && prof.reasoning_family == "effort3")
            {
                return false;
            }
            if !ctx.show_all
                && (!EngineSchema::is_option_probed_visible(opt, ctx.probed_flags)
                    || opt.cap_req().is_some_and(|req| !ctx.caps.supports(req)))
            {
                return false;
            }
            let mut hay: Vec<&str> = vec![&sec.title, &opt.label, &opt.cli_flag, &opt.key, &opt.tooltip];
            hay.extend(opt.aliases.iter().map(String::as_str));
            if is_rs && opt.key == "kv_mode" {
                hay.extend(["--kv", "--k", "--v", "kv cache"]);
            } else if is_llama_kv && opt.key == "cache_type_k" {
                hay.extend(["-ctk", "-ctv", "--cache-type-k", "--cache-type-v", "kv cache"]);
            }
            matches_filter(ctx.filter_q, &hay)
        }).collect();

        if visible_opts.is_empty() { continue; }
        let modified_cnt = visible_opts.iter()
            .filter(|o| o.key != "kv_mode" && prof.engine_opts.get(&o.key).is_some_and(|v| !o.is_default_value(v)))
            .count();
        let badge = (modified_cnt > 0).then(|| format!("{modified_cnt} set"));
        let salt = format!("eng_sec_{}_{s_idx}", schema.schema_id);
        let default_open = sec.default_open || !ctx.filter_q.trim().is_empty();

        section_disclosure(ui, pal, &salt, &sec.title, badge.as_deref(), default_open, |ui| {
            for opt in &visible_opts {
                if is_rs && opt.key == "kv_mode" {
                    draw_rustingstrata_kv_mode(ui, pal, prof);
                } else if is_llama_kv && opt.key == "cache_type_k" {
                    draw_llama_kv_mode(ui, pal, prof);
                    if llama_kv_is_separate(&prof.engine_opts) {
                        draw_option_row(ui, pal, prof, opt, ctx.caps);
                    } else {
                        draw_llama_unified_kv_row(ui, pal, prof, opt);
                    }
                } else {
                    draw_option_row(ui, pal, prof, opt, ctx.caps);
                }
            }
        });
        ui.add_space(4.0);
    }
}

fn draw_llama_reasoning_card(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, ctx: &SchemaViewCtx<'_>) {
    if (!ctx.show_all && ctx.caps.known && ctx.caps.reasoning == ReasoningKind::None)
        || !matches_filter(ctx.filter_q, &[
            "Reasoning & Thinking", "reasoning", "thinking", "enable_thinking",
            "--reasoning-effort", "--reasoning-format", "--reasoning-budget", "--chat-template-kwargs",
        ])
    {
        return;
    }

    section_disclosure(ui, pal, "llama_reasoning_sec", "Reasoning & Thinking", None, true, |ui| {
        property_row(ui, pal, "Reasoning Family", "Controls how thinking/reasoning flags are emitted for llama.cpp.", "[Quality]", |ui| {
            let mut fam = match prof.reasoning_family.as_str() { "binary" => 1u8, "effort3" => 2u8, _ => 0u8 };
            if segmented_control(ui, pal, &mut fam, &[(0, "None"), (1, "Binary"), (2, "Effort")]) {
                prof.reasoning_family = match fam { 1 => "binary", 2 => "effort3", _ => "none" }.to_string();
            }
        });
        if prof.reasoning_family == "binary" {
            property_row(ui, pal, "Thinking Mode (--chat-template-kwargs)", "Emits enable_thinking true/false.", "", |ui| {
                let mut on = prof.reasoning_mode.eq_ignore_ascii_case("on") || prof.reasoning_mode.eq_ignore_ascii_case("true");
                if capsule_switch(ui, pal, &mut on).changed() {
                    prof.reasoning_mode = if on { "on" } else { "off" }.to_string();
                }
            });
        } else if prof.reasoning_family == "effort3" {
            let choices = ctx.caps.narrowed_effort_choices().unwrap_or_else(|| {
                vec!["off".into(), "low".into(), "medium".into(), "high".into(), "xhigh".into()]
            });
            property_row(ui, pal, "Effort Level (--reasoning-effort)", "Emits --reasoning-effort <level>.", "", |ui| {
                egui::ComboBox::from_id_salt("llama_effort_combo").selected_text(&prof.reasoning_mode).show_ui(ui, |ui| {
                    for c in &choices {
                        if c != "default" { ui.selectable_value(&mut prof.reasoning_mode, c.clone(), c); }
                    }
                });
            });
        }
    });
    ui.add_space(4.0);
}

fn draw_rustingstrata_kv_mode(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile) {
    let mut split = rustingstrata_kv_is_separate(&prof.engine_opts);
    property_row(ui, pal, "KV Cache Mode (--kv / --k / --v)", "Unified emits --kv; Separate emits independent --k and --v types.", "[VRAM]", |ui| {
        if segmented_control(ui, pal, &mut split, &[(false, "Unified (--kv)"), (true, "Separate (--k / --v)")]) {
            prof.engine_opts.insert("kv_mode".to_string(), if split { "separate" } else { "unified" }.to_string());
        }
    });
}

fn draw_llama_kv_mode(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile) {
    let mut split = llama_kv_is_separate(&prof.engine_opts);
    property_row(ui, pal, "KV Cache Mode (-ctk / -ctv)", "Unified sets both -ctk and -ctv to one precision; Separate lets K and V differ.", "[VRAM]", |ui| {
        if segmented_control(ui, pal, &mut split, &[(false, "Unified (K=V)"), (true, "Separate (-ctk / -ctv)")]) {
            prof.engine_opts.insert("kv_mode".to_string(), if split { "separate" } else { "unified" }.to_string());
            if !split {
                let chosen = ["cache_type_k", "cache_type_v"].into_iter()
                    .find_map(|k| prof.engine_opts.get(k).filter(|v| !v.trim().is_empty() && !v.eq_ignore_ascii_case("default")).cloned());
                match chosen {
                    Some(v) => { prof.engine_opts.insert("cache_type_k".to_string(), v.clone()); prof.engine_opts.insert("cache_type_v".to_string(), v); }
                    None => { prof.engine_opts.remove("cache_type_k"); prof.engine_opts.remove("cache_type_v"); }
                }
            }
        }
    });
}

fn draw_llama_unified_kv_row(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, k_opt: &EngineOption) {
    let mut sel = prof.engine_opts.get("cache_type_k").or_else(|| prof.engine_opts.get("cache_type_v")).cloned().unwrap_or_else(|| k_opt.default.clone());
    property_row(ui, pal, "KV Cache Type (-ctk / -ctv)", "Applies one quantization format to both K and V caches.", "[VRAM]", |ui| {
        egui::ComboBox::from_id_salt("opt_sel_llama_unified_kv").selected_text(RichText::new(&sel).size(12.0)).show_ui(ui, |ui| {
            for item in &k_opt.options {
                if ui.selectable_value(&mut sel, item.clone(), item).changed() {
                    if k_opt.omit_default && k_opt.is_default_value(&sel) {
                        prof.engine_opts.remove("cache_type_k");
                        prof.engine_opts.remove("cache_type_v");
                    } else {
                        prof.engine_opts.insert("cache_type_k".to_string(), sel.clone());
                        prof.engine_opts.insert("cache_type_v".to_string(), sel.clone());
                    }
                }
            }
        });
    });
}

fn draw_option_row(ui: &mut Ui, pal: &Palette, prof: &mut ModelProfile, opt: &EngineOption, caps: &ModelCapabilities) {
    let cur = prof.engine_opts.get(&opt.key).cloned().unwrap_or_else(|| opt.default.clone());
    let lbl = format_label_with_flag(&opt.label, &opt.cli_flag);
    property_row(ui, pal, &lbl, &opt.tooltip, &opt.hint_tag, |ui| match opt.option_kind() {
        OptionKind::Bool => {
            let mut val = cur.trim().eq_ignore_ascii_case("true");
            if capsule_switch(ui, pal, &mut val).changed() { write_opt(prof, opt, if val { "true" } else { "false" }); }
        }
        OptionKind::Int => {
            let mut val = cur.trim().parse::<i64>().unwrap_or(0);
            let (min, max) = (opt.min.unwrap_or(-1.0) as i64, opt.max.unwrap_or(1_000_000.0) as i64);
            if ui.add(egui::DragValue::new(&mut val).range(min..=max).speed(1).suffix(unit_suffix_for(opt))).changed() {
                write_opt(prof, opt, &val.to_string());
            }
        }
        OptionKind::Float => {
            let mut val = cur.trim().parse::<f64>().unwrap_or(0.0);
            let dv = egui::DragValue::new(&mut val).range(opt.min.unwrap_or(-1.0)..=opt.max.unwrap_or(1000.0)).speed(opt.step.unwrap_or(0.05)).max_decimals(2);
            if ui.add(dv).changed() { write_opt(prof, opt, &format!("{val:.2}")); }
        }
        OptionKind::Select => {
            let choices = if opt.key == "reasoning_effort" { caps.narrowed_effort_choices().unwrap_or_else(|| opt.options.clone()) } else { opt.options.clone() };
            let mut sel = cur.clone();
            egui::ComboBox::from_id_salt(("opt_sel", &opt.key)).selected_text(RichText::new(&sel).size(12.0)).show_ui(ui, |ui| {
                for item in &choices {
                    if ui.selectable_value(&mut sel, item.clone(), item).changed() { write_opt(prof, opt, &sel); }
                }
            });
        }
        OptionKind::Text => {
            let mut txt = cur.clone();
            let mut te = egui::TextEdit::singleline(&mut txt).desired_width(160.0);
            if !opt.placeholder.is_empty() { te = te.hint_text(&opt.placeholder); }
            if ui.add(te).changed() { write_opt(prof, opt, &txt); }
        }
    });
}

fn write_opt(prof: &mut ModelProfile, opt: &EngineOption, new_val: &str) {
    if opt.omit_default && opt.is_default_value(new_val) { prof.engine_opts.remove(&opt.key); }
    else { prof.engine_opts.insert(opt.key.clone(), new_val.to_string()); }
}

/// Counts schema options currently filtered out by GGUF capability or `--help` probe rules.
pub(super) fn count_hidden_options(prof: &ModelProfile, ctx: &SchemaViewCtx<'_>) -> usize {
    ctx.schema.all_options().filter(|opt| {
        if opt.key == "kv_mode" || option_managed_elsewhere(ctx.schema, prof, opt) { return false; }
        !EngineSchema::is_option_probed_visible(opt, ctx.probed_flags)
            || opt.cap_req().is_some_and(|req| !ctx.caps.supports(req))
    }).count()
}

fn unit_suffix_for(opt: &EngineOption) -> &'static str {
    let lbl = opt.label.to_ascii_lowercase();
    if lbl.contains("(mib)") { " MiB" }
    else if lbl.contains("(gib)") { " GiB" }
    else if lbl.contains("(s)") { " s" }
    else if lbl.contains("(min)") { " min" }
    else if lbl.contains("tokens") { " tok" }
    else { "" }
}