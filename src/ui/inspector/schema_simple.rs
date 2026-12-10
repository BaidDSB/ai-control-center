use super::aux_pickers::{cached_models_for_format, hint_tag_colors, render_context_size_selector, render_engine_schemas_footer, render_model_capability_bar};
use crate::ui::theme::{file_dialog_in, pasteable_singleline, pill_switch, UiPalette};
use crate::ui::widgets::{capsule_toggle_labeled, ghost_badge, property_row, property_row_wide, recessed_subcard};
use crate::config::{probe_gguf_header, scan_gguf_models, suggest_matching_aux_gguf, EngineOptionSpec, EngineSchema, GgufInfo, LiveEngineOption, LiveEngineSection, ModelCapabilities, ModelSpec, ProfileRpcPolicy, ReasoningKind, RpcFallbackPolicy};
use eframe::egui;
use std::collections::HashMap;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_live_sections(
    ui: &mut egui::Ui,
    spec: &mut ModelSpec,
    schema_id: &str,
    sections: &[LiveEngineSection],
    probed_flags: &[String],
    model_caps: &ModelCapabilities,
    show_all_caps: bool,
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    id_salt: &str,
) {
    let (c_vram, c_speed, c_qual, c_ram) = hint_tag_colors(is_light);
    let search_q = crate::ui::widgets::active_inspector_search_query(ui.ctx());
    let rs_kv_sep = schema_id == "rustingstrata"
        && crate::config::rustingstrata_kv_is_separate(&spec.engine_opts);
    for (sidx, sec) in sections.iter().enumerate() {
        let visible_opts: Vec<&LiveEngineOption> = sec
            .options
            .iter()
            .filter(|o| {
                if !o.is_visible_for_probed(probed_flags) {
                    return false;
                }
                if !o.is_visible_for_caps(model_caps, show_all_caps) {
                    return false;
                }
                if schema_id == "rustingstrata"
                    && ((rs_kv_sep && o.key == "kv")
                        || (!rs_kv_sep && (o.key == "kv_k" || o.key == "kv_v")))
                {
                    return false;
                }
                if search_q.is_empty() {
                    return true;
                }
                let mut extras: Vec<&str> = vec![o.key.as_str(), sec.title.as_str()];
                for a in &o.aliases {
                    extras.push(a.as_str());
                }
                crate::ui::widgets::matches_inspector_search_text(
                    &search_q,
                    &o.label,
                    Some(o.cli_flag.as_str()),
                    &extras,
                    &o.tooltip,
                )
            })
            .collect();
        if visible_opts.is_empty() {
            continue;
        }
        let tuned_cnt = visible_opts
            .iter()
            .filter(|o| {
                spec.engine_opts.get(&o.key).is_some_and(|v| {
                    !matches!(
                        v.trim().to_ascii_lowercase().as_str(),
                        "" | "default" | "false" | "0" | "0.0" | "0.00" | "-1"
                    )
                })
            })
            .count();
        let tuned_lbl = format!("{tuned_cnt} tuned");
        let sec_badge = if tuned_cnt > 0 {
            Some((tuned_lbl.as_str(), pal.accent))
        } else {
            None
        };
        crate::ui::widgets::inspector_section_with_badge(
            ui,
            pal,
            (id_salt, schema_id, "sec", sidx),
            &sec.title,
            sec.default_open,
            sec_badge,
            |ui| {
                for opt in visible_opts {
                    if !search_q.is_empty() {
                        crate::ui::widgets::record_inspector_search_hit(ui.ctx());
                    }
                    let tag_col = match opt.hint_tag.as_str() {
                        "[VRAM]" => c_vram,
                        "[Speed]" => c_speed,
                        "[Quality]" => c_qual,
                        _ => c_ram,
                    };
                    let flag_opt = if opt.cli_flag.trim().is_empty() {
                        None
                    } else {
                        Some(opt.cli_flag.as_str())
                    };
                    crate::ui::widgets::property_row_unfiltered(
                        ui,
                        pal,
                        &opt.label,
                        flag_opt,
                        &opt.tooltip,
                        |ui| {
                        match (
                            schema_id,
                            opt.key.as_str(),
                            opt.kind_norm().to_ascii_lowercase().as_str(),
                        ) {
                            ("rustingstrata", "kv_mode", _) => {
                                let mut mode_idx: u8 = if rs_kv_sep { 1 } else { 0 };
                                if crate::ui::widgets::segmented_toggle(
                                    ui,
                                    pal,
                                    &mut mode_idx,
                                    &[(0u8, "Unified (--kv)"), (1u8, "Separate (--k / --v)")],
                                ) {
                                    if mode_idx == 1 {
                                        spec.engine_opts.insert(
                                            "kv_mode".to_string(),
                                            "separate".to_string(),
                                        );
                                    } else {
                                        let has_sep =
                                            spec.engine_opts.get("kv_k").is_some_and(|v| {
                                                let t = v.trim();
                                                !t.is_empty() && !t.eq_ignore_ascii_case("default")
                                            }) || spec.engine_opts.get("kv_v").is_some_and(|v| {
                                                let t = v.trim();
                                                !t.is_empty() && !t.eq_ignore_ascii_case("default")
                                            });
                                        if has_sep {
                                            spec.engine_opts.insert(
                                                "kv_mode".to_string(),
                                                "unified".to_string(),
                                            );
                                        } else {
                                            spec.engine_opts.remove("kv_mode");
                                        }
                                    }
                                }
                            }
                            (_, _, "bool") => {
                                let default = opt.default_bool();
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .map(|s| EngineOptionSpec::parse_bool(s, default))
                                    .unwrap_or(default);
                                let prev = cur;
                                pill_switch(
                                    ui,
                                    &mut cur,
                                    "ON",
                                    "OFF",
                                    edit_mode,
                                    pal,
                                    &opt.tooltip,
                                );
                                if cur != prev {
                                    if cur == default {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(
                                            opt.key.clone(),
                                            if cur { "true" } else { "false" }.to_string(),
                                        );
                                    }
                                }
                            }
                            (_, _, "int") => {
                                let default = opt.default_i32();
                                let min = opt.min.unwrap_or(-1.0) as i32;
                                let max = opt.max.unwrap_or(16384.0) as i32;
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .and_then(|s| s.trim().parse::<i32>().ok())
                                    .unwrap_or(default);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut cur)
                                            .range(min..=max)
                                            .suffix(if opt.label.contains("(MiB)") {
                                                " MiB"
                                            } else if opt.label.contains("(GiB)") {
                                                " GiB"
                                            } else if opt.label.contains("(MB)") {
                                                " MB"
                                            } else if opt.label.contains("(s)") {
                                                " s"
                                            } else if opt.label.contains("(min)") {
                                                " min"
                                            } else if opt.label.contains("(ms)") {
                                                " ms"
                                            } else {
                                                ""
                                            }),
                                    )
                                    .on_hover_text(&opt.tooltip)
                                    .changed()
                                {
                                    if cur == default {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.clone(), cur.to_string());
                                    }
                                }
                            }
                            (_, _, "float") => {
                                let default = opt.default_f32();
                                let min = opt.min.unwrap_or(0.0) as f32;
                                let max = opt.max.unwrap_or(1.0) as f32;
                                let step = opt.step.unwrap_or(0.05);
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .and_then(|s| s.trim().parse::<f32>().ok())
                                    .unwrap_or(default);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut cur)
                                            .speed(step)
                                            .range(min..=max),
                                    )
                                    .on_hover_text(&opt.tooltip)
                                    .changed()
                                {
                                    if (cur - default).abs() < 1e-4 {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts
                                            .insert(opt.key.clone(), format!("{cur:.2}"));
                                    }
                                }
                            }
                            (_, _, "select") => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .cloned()
                                    .unwrap_or_else(|| opt.default.clone());
                                let prev = cur.clone();
                                let effective_choices: Vec<&String> = if !show_all_caps
                                    && opt.key == "reasoning_effort"
                                    && let ReasoningKind::EffortDiscrete(ref detected) =
                                        model_caps.reasoning
                                {
                                    let has_match = opt.options.iter().any(|c| {
                                        detected.iter().any(|d| d.eq_ignore_ascii_case(c))
                                    });
                                    if has_match {
                                        opt.options
                                            .iter()
                                            .filter(|c| {
                                                let lc = c.trim().to_ascii_lowercase();
                                                matches!(
                                                    lc.as_str(),
                                                    "" | "default" | "none" | "off"
                                                ) || detected
                                                    .iter()
                                                    .any(|d| d.eq_ignore_ascii_case(c))
                                                    || c.eq_ignore_ascii_case(&cur)
                                            })
                                            .collect()
                                    } else {
                                        opt.options.iter().collect()
                                    }
                                } else {
                                    opt.options.iter().collect()
                                };
                                egui::ComboBox::from_id_salt((
                                    id_salt,
                                    schema_id,
                                    "opt",
                                    &opt.key,
                                ))
                                .selected_text(&cur)
                                .width(175.0)
                                .show_ui(ui, |ui| {
                                    for choice in effective_choices {
                                        ui.selectable_value(&mut cur, choice.clone(), choice);
                                    }
                                });
                                if cur != prev {
                                    if cur.eq_ignore_ascii_case(opt.default.trim()) {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.clone(), cur);
                                    }
                                }
                            }
                            _ => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .cloned()
                                    .unwrap_or_else(|| opt.default.clone());
                                if pasteable_singleline(ui, &mut cur, 210.0, &opt.placeholder)
                                    .on_hover_text(&opt.tooltip)
                                    .changed()
                                {
                                    if cur.trim() == opt.default.trim() {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.clone(), cur);
                                    }
                                }
                            }
                        }
                        if show_hints && !opt.hint_tag.is_empty() {
                            ghost_badge(
                                ui,
                                pal,
                                tag_col,
                                opt.hint_tag.trim_matches(['[', ']']),
                            );
                        }
                    });
                    if show_hints && !opt.tooltip.is_empty() {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&opt.tooltip)
                                    .size(10.0)
                                    .color(pal.muted),
                            )
                            .selectable(false),
                        );
                    }
                    ui.add_space(2.0);
                }
            },
        );
    }
}


#[allow(clippy::too_many_arguments)]
pub(crate) fn render_schema_spec_inspector(
    ui: &mut egui::Ui,
    spec: &mut ModelSpec,
    schema: &EngineSchema,
    probed_flags: &[String],
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    models_dir: &str,
    mmproj_dir: &str,
    mtp_dir: &str,
    scanned_models: &mut Vec<String>,
    scanned_mmproj: &[String],
    scanned_mtp: &[String],
    gguf_cache: &mut HashMap<String, GgufInfo>,
    port_val: &mut u16,
    secondary_rpc_ep: Option<&str>,
    rpc_fallback: RpcFallbackPolicy,
    local_twin_candidates: &[(String, String)],
    paired_rpc_partner_name: Option<&str>,
    id_salt: &str,
    trigger_save_msg: &mut Option<String>,
) {
    let live = crate::config::get_live_engine_schema(schema.schema_id);
    let cache_key = format!("{models_dir}::{}", spec.model_rel_path);
    let ginfo = if spec.model_rel_path.trim().is_empty() {
        GgufInfo::default()
    } else {
        gguf_cache
            .entry(cache_key)
            .or_insert_with(|| probe_gguf_header(models_dir, &spec.model_rel_path))
            .clone()
    };
    let model_caps = ginfo.capabilities.clone();
    let hidden_cap_count: usize = live
        .sections
        .iter()
        .flat_map(|s| s.options.iter())
        .filter(|o| {
            o.is_visible_for_probed(probed_flags) && !o.is_visible_for_caps(&model_caps, false)
        })
        .count();
    let mut show_all_caps = false;
    let warn_col = if is_light {
        egui::Color32::from_rgb(168, 98, 8)
    } else {
        egui::Color32::from_rgb(251, 191, 36)
    };
    let ok_col = if is_light {
        egui::Color32::from_rgb(14, 124, 78)
    } else {
        egui::Color32::from_rgb(52, 211, 153)
    };

    // TOP SUB-CARD: CAPABILITY BADGES, PRESETS, MODEL FILE, CORE CONTEXT & AUX FILES
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());

        ui.horizontal_wrapped(|ui| {
            ghost_badge(ui, pal, pal.accent, &format!("Schema: {}", live.display_name));
            if live.supports_rpc {
                ghost_badge(ui, pal, ok_col, "LAN RPC: Supported");
            } else {
                ghost_badge(ui, pal, pal.muted, "LAN RPC: Local Only");
            }
            if !probed_flags.is_empty() {
                ghost_badge(ui, pal, ok_col, &format!("Probed: {} flags", probed_flags.len()));
            }
        });

        if model_caps.probed {
            ui.add_space(3.0);
        }
        show_all_caps = render_model_capability_bar(
            ui,
            pal,
            id_salt,
            &model_caps,
            hidden_cap_count,
            is_light,
        );

        let unused = live.unused_options_for_version(&spec.engine_opts, probed_flags);
        if !unused.is_empty() {
            let names: Vec<&str> = unused.iter().map(|o| o.cli_flag.as_str()).collect();
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(format!(
                    "Note: {} saved option(s) unused by this probed version ({}) — values preserved if you switch back.",
                    unused.len(),
                    names.join(", ")
                ))
                .size(10.5)
                .color(warn_col),
            );
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        let mut model_choices =
            cached_models_for_format(ui, models_dir, live.model_format, scanned_models, false);
        if edit_mode {
            property_row_wide(
                ui,
                pal,
                &format!("Model ({})", live.model_format.label()),
                Some(schema.model_flag),
                "Model file filtered to formats supported by this engine.",
                |ui| {
                    if ui.button("Pick...").clicked()
                        && let Some(p) = file_dialog_in(models_dir)
                            .add_filter(
                                schema.model_format.label(),
                                schema.model_format.extensions(),
                            )
                            .pick_file()
                    {
                        spec.model_rel_path = p
                            .strip_prefix(models_dir)
                            .map(|r| r.to_string_lossy().to_string())
                            .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        gguf_cache.remove(&format!("{models_dir}::{}", spec.model_rel_path));
                        *trigger_save_msg =
                            Some(format!("Linked model '{}'.", spec.model_rel_path));
                    }
                    if ui.button("Rescan").clicked() {
                        *scanned_models = scan_gguf_models(models_dir);
                        model_choices = cached_models_for_format(
                            ui,
                            models_dir,
                            schema.model_format,
                            scanned_models,
                            true,
                        );
                        let _ = &model_choices;
                        gguf_cache.clear();
                    }
                    let prev_model = spec.model_rel_path.clone();
                    egui::ComboBox::from_id_salt((id_salt, "schema_model_combo", schema.schema_id))
                        .width(235.0)
                        .selected_text(&spec.model_rel_path)
                        .show_ui(ui, |ui| {
                            for m in &model_choices {
                                ui.selectable_value(&mut spec.model_rel_path, m.clone(), m);
                            }
                        });
                    if spec.model_rel_path != prev_model {
                        *trigger_save_msg =
                            Some(format!("Updated model file to '{}'.", spec.model_rel_path));
                    }
                },
            );

            property_row_wide(
                ui,
                pal,
                "OWU Alias",
                None,
                "Sets the model ID exposed in Open WebUI & llama-swap routing.",
                |ui| {
                    pasteable_singleline(ui, &mut spec.alias, 195.0, "Model alias...");
                    capsule_toggle_labeled(ui, pal, &mut spec.use_alias, "Enable");
                },
            );

            property_row(
                ui,
                pal,
                "Direct Launch Port",
                None,
                "Local TCP port for direct launch (Routing Sets inject ${PORT} automatically).",
                |ui| {
                    ui.add(egui::DragValue::new(port_val).range(1024..=65535));
                },
            );
        } else {
            property_row(
                ui,
                pal,
                "Model File",
                Some(schema.model_flag),
                "Unlock Edit Mode in the left nav rail to change the bound model file.",
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&spec.model_rel_path)
                                .size(11.5)
                                .monospace()
                                .color(pal.text),
                        )
                        .truncate()
                        .selectable(false),
                    );
                },
            );
        }

        if !schema.ctx_flag.is_empty() {
            property_row_wide(
                ui,
                pal,
                "Context Size",
                Some(schema.ctx_flag),
                "Total token context window.",
                |ui| {
                    render_context_size_selector(
                        ui,
                        id_salt,
                        &mut spec.ctx_size,
                        &[8192, 16384, 32768, 65536, 131072, 262144],
                        "Select a preset context window or pick Custom... to type any token count.",
                    );
                },
            );
        }

        if let Some(p_flag) = schema.parallel_flag {
            property_row(
                ui,
                pal,
                "Parallel Slots",
                Some(p_flag),
                "Concurrent serving slots.",
                |ui| {
                    ui.add(egui::DragValue::new(&mut spec.parallel_slots).range(1..=16));
                },
            );
        }

        if let Some(mm_flag) = schema.mmproj_flag {
            property_row_wide(
                ui,
                pal,
                "Vision Projector",
                Some(mm_flag),
                "Attach a multimodal vision projector file.",
                |ui| {
                    if capsule_toggle_labeled(ui, pal, &mut spec.use_mmproj, "Enable").changed()
                        && spec.use_mmproj
                        && spec.mmproj_rel_path.trim().is_empty()
                        && let Some(auto_pick) =
                            suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mmproj, true)
                    {
                        spec.mmproj_rel_path = auto_pick;
                    }
                    if spec.use_mmproj {
                        let eff_mm_dir = if mmproj_dir.trim().is_empty() {
                            models_dir
                        } else {
                            mmproj_dir
                        };
                        if ui.button("Pick...").clicked()
                            && let Some(p) = file_dialog_in(eff_mm_dir)
                                .add_filter("GGUF", &["gguf", "GGUF"])
                                .pick_file()
                        {
                            spec.mmproj_rel_path = p
                                .strip_prefix(eff_mm_dir)
                                .or_else(|_| p.strip_prefix(models_dir))
                                .map(|r| r.to_string_lossy().to_string())
                                .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        }
                        if ui.button("Auto").clicked()
                            && let Some(auto_pick) = suggest_matching_aux_gguf(
                                &spec.model_rel_path,
                                scanned_mmproj,
                                true,
                            )
                        {
                            spec.mmproj_rel_path = auto_pick;
                        }
                        let sel_txt = if spec.mmproj_rel_path.trim().is_empty() {
                            "(Select mmproj .gguf...)"
                        } else {
                            spec.mmproj_rel_path.as_str()
                        };
                        egui::ComboBox::from_id_salt((id_salt, "schema_mmproj_combo"))
                            .width(190.0)
                            .selected_text(sel_txt)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut spec.mmproj_rel_path,
                                    String::new(),
                                    "(None)",
                                );
                                for m in scanned_mmproj.iter() {
                                    ui.selectable_value(&mut spec.mmproj_rel_path, m.clone(), m);
                                }
                            });
                    }
                },
            );
        }

        if let Some(mtp_flag) = schema.mtp_flag {
            let draft_lbl = if mtp_flag == "--draft-model" {
                "Draft Model"
            } else {
                "MTP / Draft Model"
            };
            property_row_wide(
                ui,
                pal,
                draft_lbl,
                Some(mtp_flag),
                "Optional external draft or MTP accelerator model.",
                |ui| {
                    let mut draft_on = spec.is_mtp_draft_enabled();
                    if capsule_toggle_labeled(ui, pal, &mut draft_on, "Enable").changed() {
                        spec.use_mtp_draft_model = Some(draft_on);
                        if draft_on
                            && spec.mtp_draft_model_rel.trim().is_empty()
                            && let Some(auto_pick) = suggest_matching_aux_gguf(
                                &spec.model_rel_path,
                                scanned_mtp,
                                false,
                            )
                        {
                            spec.mtp_draft_model_rel = auto_pick;
                        }
                    }
                    if draft_on {
                        let eff_mtp_dir = if mtp_dir.trim().is_empty() {
                            models_dir
                        } else {
                            mtp_dir
                        };
                        if ui.button("Pick...").clicked()
                            && let Some(p) = file_dialog_in(eff_mtp_dir)
                                .add_filter("GGUF", &["gguf", "GGUF"])
                                .pick_file()
                        {
                            spec.mtp_draft_model_rel = p
                                .strip_prefix(eff_mtp_dir)
                                .or_else(|_| p.strip_prefix(models_dir))
                                .map(|r| r.to_string_lossy().to_string())
                                .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        }
                        if ui.button("Auto").clicked()
                            && let Some(auto_pick) = suggest_matching_aux_gguf(
                                &spec.model_rel_path,
                                scanned_mtp,
                                false,
                            )
                        {
                            spec.mtp_draft_model_rel = auto_pick;
                        }
                        let sel_txt = if spec.mtp_draft_model_rel.trim().is_empty() {
                            "(Select draft/MTP .gguf...)"
                        } else {
                            spec.mtp_draft_model_rel.as_str()
                        };
                        egui::ComboBox::from_id_salt((id_salt, "schema_mtp_combo"))
                            .width(190.0)
                            .selected_text(sel_txt)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut spec.mtp_draft_model_rel,
                                    String::new(),
                                    "(None)",
                                );
                                for m in scanned_mtp.iter() {
                                    ui.selectable_value(
                                        &mut spec.mtp_draft_model_rel,
                                        m.clone(),
                                        m,
                                    );
                                }
                            });
                    }
                },
            );
        }
    });

    if live.supports_rpc {
        let (c_vram, c_speed, c_qual, _c_ram) = hint_tag_colors(is_light);
        ui.add_space(6.0);
        recessed_subcard(ui, pal, |ui| {
            ui.set_min_width(ui.available_width());
            property_row_wide(
                ui,
                pal,
                "LAN RPC VRAM Pool",
                Some("--rpc"),
                "Pools remote GPU VRAM from the centralized Secondary Node configured in Setup -> LAN & Nodes.",
                |ui| {
                    if spec.use_rpc {
                        if let Some(ep) = secondary_rpc_ep {
                            ghost_badge(ui, pal, c_vram, &format!("-> {ep}"));
                        } else {
                            ghost_badge(ui, pal, c_qual, "Configure in Setup -> LAN & Nodes");
                        }
                    } else if let Some(partner) = paired_rpc_partner_name {
                        let pair_col = if is_light {
                            egui::Color32::from_rgb(8, 120, 145)
                        } else {
                            egui::Color32::from_rgb(34, 211, 238)
                        };
                        ghost_badge(ui, pal, pair_col, &format!("Paired Twin for: {partner}"));
                    }
                    pill_switch(
                        ui,
                        &mut spec.use_rpc,
                        "RPC: ON",
                        "RPC: OFF",
                        edit_mode,
                        pal,
                        "Pools remote GPU VRAM from the Secondary Node (requires matching ik_llama rpc-server).",
                    );
                },
            );

            if spec.use_rpc {
                let mut cur_pol = spec.rpc_policy.unwrap_or(match rpc_fallback {
                    RpcFallbackPolicy::Auto => ProfileRpcPolicy::Auto,
                    RpcFallbackPolicy::Strict => ProfileRpcPolicy::Strict,
                });
                let prev_pol = cur_pol;
                property_row(
                    ui,
                    pal,
                    "RPC Fallback Policy",
                    None,
                    "Behavior when the Secondary RPC node is offline.",
                    |ui| {
                        egui::ComboBox::from_id_salt((id_salt, "schema_rpc_policy_combo"))
                            .width(195.0)
                            .selected_text(cur_pol.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut cur_pol,
                                    ProfileRpcPolicy::Auto,
                                    ProfileRpcPolicy::Auto.label(),
                                );
                                ui.selectable_value(
                                    &mut cur_pol,
                                    ProfileRpcPolicy::Strict,
                                    ProfileRpcPolicy::Strict.label(),
                                );
                                ui.selectable_value(
                                    &mut cur_pol,
                                    ProfileRpcPolicy::PairedFallback,
                                    ProfileRpcPolicy::PairedFallback.label(),
                                );
                            });
                    },
                );
                if cur_pol != prev_pol {
                    spec.rpc_policy = Some(cur_pol);
                }

                if cur_pol == ProfileRpcPolicy::PairedFallback {
                    property_row_wide(
                        ui,
                        pal,
                        "Paired Local Twin",
                        None,
                        "Local non-RPC profile launched automatically when the Secondary node is offline.",
                        |ui| {
                            let sel_label = local_twin_candidates
                                .iter()
                                .find(|(id, _)| id == &spec.rpc_fallback_profile_id)
                                .map(|(_, lbl)| lbl.as_str())
                                .unwrap_or("(Select local non-RPC profile...)");
                            if let Some((_, twin_lbl)) = local_twin_candidates
                                .iter()
                                .find(|(id, _)| id == &spec.rpc_fallback_profile_id)
                            {
                                ghost_badge(ui, pal, c_speed, &format!("Twin: {twin_lbl}"));
                            } else {
                                ghost_badge(ui, pal, c_qual, "Pick a local twin");
                            }
                            egui::ComboBox::from_id_salt((id_salt, "schema_rpc_twin_combo"))
                                .width(190.0)
                                .selected_text(sel_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut spec.rpc_fallback_profile_id,
                                        String::new(),
                                        "(None)",
                                    );
                                    for (tid, tlbl) in local_twin_candidates {
                                        ui.selectable_value(
                                            &mut spec.rpc_fallback_profile_id,
                                            tid.clone(),
                                            tlbl,
                                        );
                                    }
                                });
                        },
                    );
                }
            }
        });
    }

    ui.add_space(6.0);

    // Dynamic Engine Schema Sections (100% from engine_schemas.toml)
    render_live_sections(
        ui,
        spec,
        &live.schema_id,
        &live.sections,
        probed_flags,
        &model_caps,
        show_all_caps,
        edit_mode,
        show_hints,
        is_light,
        pal,
        id_salt,
    );

    // Extra / Custom Flags passthrough
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        property_row_wide(
            ui,
            pal,
            "Extra Flags",
            None,
            "Optional extra CLI flags appended verbatim to the generated engine command.",
            |ui| {
                pasteable_singleline(ui, &mut spec.extra_args, 310.0, "--any-extra-flag value");
            },
        );
    });

    render_engine_schemas_footer(ui, pal);
}
