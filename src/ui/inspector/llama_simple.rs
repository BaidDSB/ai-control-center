use super::aux_pickers::{hint_tag_colors, render_context_size_selector, render_engine_schemas_footer, render_model_capability_bar};
use super::schema_simple::render_live_sections;
use crate::ui::theme::{file_dialog_in, pasteable_singleline, pill_switch, plain_help_row, UiPalette};
use crate::ui::widgets::{capsule_toggle, capsule_toggle_labeled, ghost_badge, inspector_section, property_row, property_row_wide, recessed_subcard, vram_budget_bar};
use crate::config::{estimate_profile_vram, probe_gguf_header, scan_gguf_models, suggest_matching_aux_gguf, GgufInfo, ModelSpec, ProfileRpcPolicy, ReasoningKind, RpcFallbackPolicy};
use crate::runtime;
use eframe::egui;
use std::collections::HashMap;

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_spec_inspector(
    ui: &mut egui::Ui,
    spec: &mut ModelSpec,
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    models_dir: &str,
    mmproj_dir: &str,
    mtp_dir: &str,
    scanned_models: &mut Vec<String>,
    scanned_mmproj: &mut Vec<String>,
    scanned_mtp: &mut Vec<String>,
    gguf_cache: &mut HashMap<String, GgufInfo>,
    port_val: &mut u16,
    secondary_rpc_ep: Option<&str>,
    rpc_fallback: RpcFallbackPolicy,
    local_twin_candidates: &[(String, String)],
    paired_rpc_partner_name: Option<&str>,
    local_vram_mib: Option<u64>,
    id_salt: &str,
    trigger_save_msg: &mut Option<String>,
) {
    let (c_vram, c_speed, c_qual, c_ram) = hint_tag_colors(is_light);
    let llama_cfg = crate::config::get_live_llama_cpp_schema();

    // TOP SUB-CARD: MODEL FILE, ALIAS, DIRECT PORT & VISION PROJECTOR (mmproj)
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        if edit_mode {
            property_row_wide(
                ui,
                pal,
                "Model File",
                Some("-m"),
                "Primary GGUF weight file inside your Models Folder.",
                |ui| {
                    if ui.button("Pick...").clicked()
                        && let Some(p) = file_dialog_in(models_dir)
                            .add_filter("GGUF", &["gguf", "GGUF"])
                            .pick_file()
                    {
                        spec.model_rel_path = p
                            .strip_prefix(models_dir)
                            .map(|r| r.to_string_lossy().to_string())
                            .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        gguf_cache.remove(&format!("{models_dir}::{}", spec.model_rel_path));
                        *trigger_save_msg =
                            Some(format!("Linked GGUF '{}'.", spec.model_rel_path));
                    }
                    if ui.button("Rescan").clicked() {
                        *scanned_models = scan_gguf_models(models_dir);
                        gguf_cache.clear();
                    }
                    let prev_model = spec.model_rel_path.clone();
                    egui::ComboBox::from_id_salt((id_salt, "gguf_combo"))
                        .width(235.0)
                        .selected_text(&spec.model_rel_path)
                        .show_ui(ui, |ui| {
                            for m in scanned_models.iter() {
                                ui.selectable_value(&mut spec.model_rel_path, m.clone(), m);
                            }
                        });
                    if spec.model_rel_path != prev_model {
                        *trigger_save_msg =
                            Some(format!("Updated GGUF file to '{}'.", spec.model_rel_path));
                    }
                },
            );

            property_row_wide(
                ui,
                pal,
                "OWU Alias",
                Some("--alias"),
                "Sets the model ID shown in Open WebUI & llama-swap routing.",
                |ui| {
                    pasteable_singleline(ui, &mut spec.alias, 200.0, "Model alias...");
                    capsule_toggle_labeled(ui, pal, &mut spec.use_alias, "Enable");
                },
            );

            property_row(
                ui,
                pal,
                "Direct Launch Port",
                Some("--port"),
                "Local TCP port for direct single-profile launch (Routing Sets use the global API port).",
                |ui| {
                    ui.add(egui::DragValue::new(port_val).range(1024..=65535));
                },
            );
        } else {
            property_row(
                ui,
                pal,
                "Model File",
                Some("-m"),
                "Unlock Edit Mode in the left nav rail to change the bound GGUF file.",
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

        property_row_wide(
            ui,
            pal,
            "Vision Projector",
            Some("--mmproj"),
            "Enable multimodal/vision support (--mmproj <path>). Set a dedicated mmproj folder in Setup -> Paths & Folders.",
            |ui| {
                // Anchor Enable toggle flush-right so it never shifts; picker controls open to its left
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
                    if ui
                        .button("Pick...")
                        .on_hover_text("Pick any mmproj .gguf file from disk.")
                        .clicked()
                        && let Some(p) = file_dialog_in(eff_mm_dir)
                            .add_filter("GGUF", &["gguf", "GGUF"])
                            .pick_file()
                    {
                        spec.mmproj_rel_path = p
                            .strip_prefix(eff_mm_dir)
                            .map(|r| r.to_string_lossy().to_string())
                            .unwrap_or_else(|_| p.to_string_lossy().to_string());
                    }
                    if ui
                        .button("Rescan")
                        .on_hover_text("Rescan mmproj folder for .gguf files.")
                        .clicked()
                    {
                        *scanned_mmproj = scan_gguf_models(eff_mm_dir);
                    }
                    if ui
                        .button("Auto")
                        .on_hover_text("Auto-match the closest mmproj .gguf for this model.")
                        .clicked()
                        && let Some(best) =
                            suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mmproj, true)
                    {
                        spec.mmproj_rel_path = best;
                    }
                    let sel_txt = if spec.mmproj_rel_path.trim().is_empty() {
                        "(Select mmproj .gguf...)"
                    } else {
                        spec.mmproj_rel_path.as_str()
                    };
                    egui::ComboBox::from_id_salt((id_salt, "mmproj_combo"))
                        .width(190.0)
                        .selected_text(sel_txt)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut spec.mmproj_rel_path, String::new(), "(None)");
                            for m in scanned_mmproj.iter() {
                                ui.selectable_value(&mut spec.mmproj_rel_path, m.clone(), m);
                            }
                        });
                }
            },
        );
    });

    ui.add_space(6.0);

    // CACHED GGUF HEADER PROBE + MISSION CENTER PRE-LAUNCH VRAM ESTIMATOR
    let cache_key = format!("{models_dir}::{}", spec.model_rel_path);
    let ginfo = gguf_cache
        .entry(cache_key)
        .or_insert_with(|| probe_gguf_header(models_dir, &spec.model_rel_path))
        .clone();
    let model_caps = ginfo.capabilities.clone();
    let mut hidden_cap_count = 0usize;
    if model_caps.probed {
        if !model_caps.is_moe {
            hidden_cap_count += 1;
        }
        if !model_caps.has_swa {
            hidden_cap_count += 1;
        }
        if !model_caps.is_recurrent {
            hidden_cap_count += 1;
        }
        if model_caps.reasoning_is_absent() {
            hidden_cap_count += 1;
        }
    }
    hidden_cap_count += llama_cfg
        .sections
        .iter()
        .flat_map(|s| s.options.iter())
        .filter(|o| !o.is_visible_for_caps(&model_caps, false))
        .count();

    if ginfo.valid {
        let layers_txt = ginfo
            .block_count
            .map(|b| format!("{b} layers"))
            .unwrap_or_default();
        let ctx_txt = ginfo
            .context_length
            .map(|c| format!("native {c}"))
            .unwrap_or_default();
        let exp_txt = ginfo
            .expert_count
            .map(|e| format!(" | {e} MoE experts"))
            .unwrap_or_default();
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "GGUF Metadata: {:.1} GB | Arch: {} | {} | {}{}",
                    ginfo.file_size_gb, ginfo.arch, layers_txt, ctx_txt, exp_txt
                ))
                .size(10.5)
                .monospace()
                .color(if edit_mode { pal.edit_hl } else { pal.accent }),
            )
            .selectable(false),
        );
        ui.add_space(3.0);

        if let Some(est) = estimate_profile_vram(&ginfo, spec) {
            let cap_gb = local_vram_mib.filter(|&m| m > 0).map(|m| m as f64 / 1024.0);
            let (fit_tag, fit_col) = if let Some(cap) = cap_gb {
                let ratio = est.total_vram_gb / cap;
                if ratio > 0.98 {
                    if spec.use_rpc {
                        (format!(">{cap:.1} GB local — RPC Pool"), c_vram)
                    } else {
                        (
                            format!("Exceeds {cap:.1} GB VRAM"),
                            if is_light {
                                egui::Color32::from_rgb(185, 28, 28)
                            } else {
                                egui::Color32::from_rgb(248, 113, 113)
                            },
                        )
                    }
                } else if ratio > 0.85 {
                    (format!("Tight on {cap:.1} GB GPU"), c_qual)
                } else {
                    (format!("Fits {cap:.1} GB GPU"), c_speed)
                }
            } else {
                (String::new(), pal.muted)
            };

            vram_budget_bar(
                ui,
                pal,
                est.weights_vram_gb,
                est.kv_cache_gb,
                est.overhead_gb,
                est.total_ram_offload_gb,
                cap_gb,
                est.is_approximate,
                &fit_tag,
                fit_col,
            );
            ui.add_space(6.0);
        }
    }

    let show_all_caps = render_model_capability_bar(
        ui,
        pal,
        id_salt,
        &model_caps,
        hidden_cap_count,
        is_light,
    );
    if model_caps.probed || show_all_caps {
        ui.add_space(4.0);
    }

    // 1. HARDWARE, VRAM SPLIT & MOE CACHE
    inspector_section(
        ui,
        pal,
        (id_salt, "sec_hw"),
        "1. Hardware, VRAM Split & MoE Cache",
        true,
        |ui| {
            let ngl_tip = "GPU Layers (-ngl): How many transformer blocks sit in GPU VRAM.\nUP: Faster tok/s, uses more VRAM.\nDOWN: Frees VRAM for bigger context.";
            property_row_wide(ui, pal, "GPU Layers", Some("-ngl"), ngl_tip, |ui| {
                if spec.ngl_mode == "custom" {
                    ui.add(egui::DragValue::new(&mut spec.ngl_layers).range(0..=999))
                        .on_hover_text(ngl_tip);
                }
                egui::ComboBox::from_id_salt((id_salt, "ngl"))
                    .width(120.0)
                    .selected_text(&spec.ngl_mode)
                    .show_ui(ui, |ui| {
                        for choice in &llama_cfg.ngl_modes {
                            ui.selectable_value(&mut spec.ngl_mode, choice.clone(), choice);
                        }
                    });
            });

            let fit_tip = "Auto-Fit (-fit): Automatic VRAM balancer.\nON: Protects against OOM.\nOFF: Strict mode — obeys exact -c and -ngl.";
            property_row_wide(ui, pal, "Auto-Fit Balancer", Some("-fit"), fit_tip, |ui| {
                if spec.fit_mode == "on" {
                    ui.add(
                        egui::DragValue::new(&mut spec.fit_target_mib)
                            .range(256..=4096)
                            .speed(64)
                            .suffix(" MiB"),
                    )
                    .on_hover_text(fit_tip);
                    ui.label(egui::RichText::new("Margin:").size(11.0).color(pal.muted));
                }
                egui::ComboBox::from_id_salt((id_salt, "fit"))
                    .width(145.0)
                    .selected_text(&spec.fit_mode)
                    .show_ui(ui, |ui| {
                        for choice in &llama_cfg.fit_modes {
                            let lbl = match choice.as_str() {
                                "on" => "on (Protect VRAM)",
                                "off" => "off (Strict)",
                                other => other,
                            };
                            ui.selectable_value(&mut spec.fit_mode, choice.clone(), lbl);
                        }
                    });
            });

            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("Speed", c_speed)],
                "GPU Layers (-ngl): UP = faster tok/s + more VRAM; DOWN = less VRAM + slower RAM compute. Auto-Fit OFF locks exact context.",
            );

            if show_all_caps || !model_caps.probed || model_caps.is_moe {
            ui.separator();

            let moe_tip = "MoE CPU Offload: Keeps attention/shared layers on GPU while moving routed MoE experts to system RAM.";
            property_row(ui, pal, "MoE CPU Offload", Some("-cmoe"), moe_tip, |ui| {
                pill_switch(
                    ui,
                    &mut spec.moe_enabled,
                    "ON",
                    "OFF",
                    edit_mode,
                    pal,
                    moe_tip,
                );
            });

            if spec.moe_enabled {
                property_row_wide(
                    ui,
                    pal,
                    "MoE Offload Scope",
                    Some("--n-cpu-moe"),
                    "All MoE on CPU (-cmoe) vs exact --n-cpu-moe layer count.",
                    |ui| {
                        if !spec.all_moe_cpu {
                            ui.add(egui::DragValue::new(&mut spec.n_cpu_moe).range(1..=99))
                                .on_hover_text(moe_tip);
                            ui.label(egui::RichText::new("Layers:").size(11.0).color(pal.muted));
                        }
                        pill_switch(
                            ui,
                            &mut spec.all_moe_cpu,
                            "All CPU (-cmoe)",
                            "Layer Count",
                            edit_mode,
                            pal,
                            "All MoE on CPU (-cmoe) vs exact --n-cpu-moe count.",
                        );
                    },
                );

                let cache_tip = "MoE Expert Cache (--moe-cache-mib): Dynamic VRAM cache for hottest MoE experts (0 = off).";
                property_row(
                    ui,
                    pal,
                    "MoE Expert Cache (MiB)",
                    Some("--moe-cache-mib"),
                    cache_tip,
                    |ui| {
                        ui.add(
                            egui::DragValue::new(&mut spec.moe_cache_mib)
                                .range(0..=6144)
                                .speed(64)
                                .suffix(" MiB"),
                        )
                        .on_hover_text(cache_tip);
                    },
                );

                if spec.moe_cache_mib > 0 {
                    let share_tip = "MoE CPU Share (--moe-cache-cpu-share): Fraction of cache misses computed by CPU instead of PCIe upload (0.00 to 1.00).";
                    property_row(
                        ui,
                        pal,
                        "MoE CPU Share",
                        Some("--moe-cache-cpu-share"),
                        share_tip,
                        |ui| {
                            ui.add(
                                egui::DragValue::new(&mut spec.moe_cache_cpu_share)
                                    .range(0.0..=1.0)
                                    .speed(0.05)
                                    .fixed_decimals(2),
                            )
                            .on_hover_text(share_tip);
                        },
                    );
                }
            }

            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("Speed", c_speed)],
                "MoE Offload: --n-cpu-moe UP = more VRAM free. Expert Cache MiB UP = higher hit rate until VRAM limit.",
            );
            }

            ui.separator();

            property_row(
                ui,
                pal,
                "Dense CPU FFN Layers",
                Some("-ncffn"),
                "Move dense FFN layers to CPU RAM to save VRAM on dense models.",
                |ui| {
                    ui.add(egui::DragValue::new(&mut spec.n_cpu_ffn).range(0..=99));
                },
            );

            property_row(
                ui,
                pal,
                "No CUDA Pinned Memory",
                Some("GGML_CUDA_NO_PINNED"),
                "Sets GGML_CUDA_NO_PINNED=1 for this server process only (prevents Windows Shared GPU memory spikes).",
                |ui| {
                    pill_switch(
                        ui,
                        &mut spec.disable_cuda_pinned,
                        "ON",
                        "OFF",
                        edit_mode,
                        pal,
                        "Sets GGML_CUDA_NO_PINNED=1 for this server process only.",
                    );
                },
            );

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
                        "Pools remote GPU VRAM from the Secondary Node.",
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
                        egui::ComboBox::from_id_salt((id_salt, "rpc_policy_combo"))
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
                            egui::ComboBox::from_id_salt((id_salt, "rpc_twin_combo"))
                                .width(190.0)
                                .selected_text(sel_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut spec.rpc_fallback_profile_id,
                                        String::new(),
                                        "(None — strip --rpc)",
                                    );
                                    for (cid, clbl) in local_twin_candidates {
                                        ui.selectable_value(
                                            &mut spec.rpc_fallback_profile_id,
                                            cid.clone(),
                                            clbl,
                                        );
                                    }
                                });
                        },
                    );
                }
            }

            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("RAM", c_ram)],
                "Dense FFN UP = frees VRAM on dense models. No CUDA Pinned ON = prevents Shared GPU spikes on Windows. RPC ON = pools remote GPU VRAM over LAN.",
            );
        },
    );

    // 2. CONTEXT & KV CACHE COMPRESSION
    inspector_section(
        ui,
        pal,
        (id_salt, "sec_ctx"),
        "2. Context & Memory Compression (KV Cache)",
        true,
        |ui| {
            let ctx_tip = "Context Size (-c): Total conversation memory in tokens. Also replaces {ctx} in custom engines like RustingStrata.";
            property_row_wide(ui, pal, "Context Size", Some("-c"), ctx_tip, |ui| {
                render_context_size_selector(
                    ui,
                    id_salt,
                    &mut spec.ctx_size,
                    &llama_cfg.ctx_presets,
                    ctx_tip,
                );
            });

            let kv_tip = "KV Cache Quantization (-ctk / -ctv): Higher (f16/q8_0) = sharper recall + more VRAM; Lower (q4_0/turbo3) = big VRAM savings.";
            property_row(ui, pal, "KV Cache Type K", Some("-ctk"), kv_tip, |ui| {
                egui::ComboBox::from_id_salt((id_salt, "ctk"))
                    .selected_text(&spec.cache_type_k)
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for k in &llama_cfg.kv_cache_types {
                            ui.selectable_value(&mut spec.cache_type_k, k.clone(), k);
                        }
                    });
            });

            property_row(ui, pal, "KV Cache Type V", Some("-ctv"), kv_tip, |ui| {
                egui::ComboBox::from_id_salt((id_salt, "ctv"))
                    .selected_text(&spec.cache_type_v)
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for v in &llama_cfg.kv_cache_types {
                            ui.selectable_value(&mut spec.cache_type_v, v.clone(), v);
                        }
                    });
            });

            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("Speed", c_speed), ("Quality", c_qual)],
                "Context UP = longer memory + higher VRAM; DOWN = frees VRAM for speed. Use turbo3 on TurboQuant fork for long dense/Gemma 4 context.",
            );

            ui.separator();

            property_row(
                ui,
                pal,
                "CPU KV Offload",
                Some("-nkvo"),
                "Keep KV cache in system RAM instead of VRAM.",
                |ui| {
                    capsule_toggle(ui, pal, &mut spec.no_kv_offload);
                },
            );

            property_row(
                ui,
                pal,
                "Unified KV Cache",
                Some("-kvu"),
                "Share a single unified KV buffer across parallel slots.",
                |ui| {
                    capsule_toggle(ui, pal, &mut spec.kv_unified);
                },
            );

            if show_all_caps || !model_caps.probed || model_caps.has_swa {
                property_row(
                    ui,
                    pal,
                    "Full Sliding Window",
                    Some("--swa-full"),
                    "Keep full SWA history instead of rolling window eviction.",
                    |ui| {
                        capsule_toggle(ui, pal, &mut spec.swa_full);
                    },
                );
            }

            if show_all_caps || !model_caps.probed || model_caps.is_recurrent {
                property_row(
                    ui,
                    pal,
                    "Context Checkpoints",
                    Some("--ctx-checkpoints"),
                    "Number of recurrent/DeltaNet state checkpoints kept for prompt reuse.",
                    |ui| {
                        ui.add(egui::DragValue::new(&mut spec.ctx_checkpoints).range(0..=64));
                    },
                );
                if model_caps.is_recurrent && spec.use_rpc {
                    ui.label(
                        egui::RichText::new(
                            "Recurrent/SSM over LAN RPC: keep -nkvo OFF and --ctx-checkpoints 0 to avoid per-turn network sync stalls.",
                        )
                        .size(10.0)
                        .color(c_qual),
                    );
                }
            }

            property_row(
                ui,
                pal,
                "Prompt Cache RAM (MiB)",
                Some("--cache-ram"),
                "System RAM budget for prompt KV caching (-1 = default, 0 = off).",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.cache_ram_mib)
                            .range(-1..=16384)
                            .speed(128)
                            .suffix(" MiB"),
                    );
                },
            );

            let par_tip = "Parallel Slots (-np / --parallel): Concurrent request slots. Keep at 1 for single-user full context per slot; higher values split KV cache across slots.";
            property_row(ui, pal, "Parallel Slots", Some("-np"), par_tip, |ui| {
                ui.add(egui::DragValue::new(&mut spec.parallel_slots).range(1..=16))
                    .on_hover_text(par_tip);
            });
        },
    );

    // 3. THINKING, SPECULATIVE / MTP & ENGINE THROUGHPUT
    inspector_section(
        ui,
        pal,
        (id_salt, "sec_think"),
        "3. Thinking, Speculative / MTP & Engine Throughput",
        true,
        |ui| {
            if show_all_caps || !model_caps.reasoning_is_absent() {
            property_row(
                ui,
                pal,
                "Reasoning Family",
                None,
                "Select how this model exposes thinking/reasoning switches.",
                |ui| {
                    egui::ComboBox::from_id_salt((id_salt, "rfam"))
                        .width(175.0)
                        .selected_text(&spec.reasoning_family)
                        .show_ui(ui, |ui| {
                            for choice in &llama_cfg.reasoning_families {
                                let lbl = match choice.as_str() {
                                    "none" => "none (Instruct)",
                                    "binary" => "binary (on/off)",
                                    "effort3" => "effort3 (low/med/xhigh)",
                                    other => other,
                                };
                                ui.selectable_value(
                                    &mut spec.reasoning_family,
                                    choice.clone(),
                                    lbl,
                                );
                            }
                        });
                },
            );

            match spec.reasoning_family.as_str() {
                "effort3" => {
                    property_row(
                        ui,
                        pal,
                        "Reasoning Effort",
                        None,
                        "Controls depth of chain-of-thought reasoning.",
                        |ui| {
                            egui::ComboBox::from_id_salt((id_salt, "eff3"))
                                .width(175.0)
                                .selected_text(&spec.reasoning_mode)
                                .show_ui(ui, |ui| {
                                    let effort_choices: Vec<String> = if !show_all_caps
                                        && let ReasoningKind::EffortDiscrete(ref detected) =
                                            model_caps.reasoning
                                    {
                                        let mut list: Vec<String> = detected.clone();
                                        if !list.iter().any(|c| c == "off") {
                                            list.push("off".to_string());
                                        }
                                        if !spec.reasoning_mode.is_empty()
                                            && !list.iter().any(|c| c == &spec.reasoning_mode)
                                        {
                                            list.push(spec.reasoning_mode.clone());
                                        }
                                        list
                                    } else {
                                        llama_cfg.reasoning_efforts.clone()
                                    };
                                    for choice in &effort_choices {
                                        let lbl = match choice.as_str() {
                                            "max" => "max (Maximum)",
                                            "xhigh" => "xhigh (Deepest)",
                                            "high" => "high (Deep)",
                                            "medium" => "medium (Balanced)",
                                            "low" => "low (Fast)",
                                            "minimal" => "minimal (Lightest)",
                                            "off" => "off (No Thinking)",
                                            other => other,
                                        };
                                        ui.selectable_value(
                                            &mut spec.reasoning_mode,
                                            choice.clone(),
                                            lbl,
                                        );
                                    }
                                });
                        },
                    );
                }
                "binary" => {
                    property_row(
                        ui,
                        pal,
                        "Thinking Mode",
                        None,
                        "Enable or disable step-by-step thinking.",
                        |ui| {
                            egui::ComboBox::from_id_salt((id_salt, "bin"))
                                .width(175.0)
                                .selected_text(&spec.reasoning_mode)
                                .show_ui(ui, |ui| {
                                    for choice in &llama_cfg.reasoning_binary {
                                        let lbl = match choice.as_str() {
                                            "on" => "on (Step-by-Step Think)",
                                            "off" => "off (Instant Direct Reply)",
                                            other => other,
                                        };
                                        ui.selectable_value(
                                            &mut spec.reasoning_mode,
                                            choice.clone(),
                                            lbl,
                                        );
                                    }
                                });
                        },
                    );
                }
                _ => {}
            }

            if spec.reasoning_family != "none" && spec.reasoning_mode != "off" {
                property_row_wide(
                    ui,
                    pal,
                    "Reasoning Format",
                    Some("--reasoning-format"),
                    "Tag format and preservation behavior for reasoning blocks.",
                    |ui| {
                        capsule_toggle_labeled(ui, pal, &mut spec.reasoning_preserve, "Preserve Think");
                        egui::ComboBox::from_id_salt((id_salt, "rfmt"))
                            .selected_text(&spec.reasoning_format)
                            .width(105.0)
                            .show_ui(ui, |ui| {
                                for rf in &llama_cfg.reasoning_formats {
                                    ui.selectable_value(&mut spec.reasoning_format, rf.clone(), rf);
                                }
                            });
                    },
                );
            }

            ui.separator();
            }

            property_row_wide(
                ui,
                pal,
                "Speculative Decoding",
                Some("--spec-type"),
                "Built-in speculative / MTP decoding acceleration.",
                |ui| {
                    if spec.effective_spec_type() != "off" {
                        ui.add(
                            egui::DragValue::new(&mut spec.mtp_draft_p_min)
                                .range(0.0..=0.99)
                                .speed(0.05)
                                .fixed_decimals(2),
                        );
                        ui.label(egui::RichText::new("Min-P:").size(11.0).color(pal.muted));
                        ui.add(egui::DragValue::new(&mut spec.mtp_draft_max).range(1..=16));
                        ui.label(egui::RichText::new("Draft Max:").size(11.0).color(pal.muted));
                    }
                    let mut cur_spec = spec.effective_spec_type().to_string();
                    let prev_spec = cur_spec.clone();
                    egui::ComboBox::from_id_salt((id_salt, "spectype"))
                        .selected_text(&cur_spec)
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            let allow_mtp_choice = show_all_caps
                                || !model_caps.probed
                                || model_caps.has_baked_mtp
                                || spec.is_mtp_draft_enabled()
                                || cur_spec == "draft-mtp";
                            for choice in &llama_cfg.spec_types {
                                if choice == "draft-mtp" && !allow_mtp_choice {
                                    continue;
                                }
                                let lbl = match choice.as_str() {
                                    "draft-mtp" => "draft-mtp (MTP)",
                                    other => other,
                                };
                                ui.selectable_value(&mut cur_spec, choice.clone(), lbl);
                            }
                        });
                    if cur_spec != prev_spec {
                        spec.set_spec_type(&cur_spec);
                    }
                },
            );

            let mtp_tip = "Attach an external MTP head or draft model GGUF (--model-draft <path>). Set a dedicated MTP / Draft folder in Setup -> Paths & Folders.";
            property_row_wide(
                ui,
                pal,
                "External MTP / Draft",
                Some("--model-draft"),
                mtp_tip,
                |ui| {
                    let mut use_mtp_file = spec.is_mtp_draft_enabled();
                    // Anchor Enable toggle flush-right so it never shifts; picker controls open to its left
                    if capsule_toggle_labeled(ui, pal, &mut use_mtp_file, "Enable").changed() {
                        spec.use_mtp_draft_model = Some(use_mtp_file);
                        if use_mtp_file
                            && spec.mtp_draft_model_rel.trim().is_empty()
                            && let Some(auto_pick) =
                                suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mtp, false)
                        {
                            spec.mtp_draft_model_rel = auto_pick;
                        }
                    }
                    if use_mtp_file {
                        let eff_mtp_dir = if mtp_dir.trim().is_empty() {
                            models_dir
                        } else {
                            mtp_dir
                        };
                        if ui
                            .button("Pick...")
                            .on_hover_text("Pick any MTP / draft .gguf file from disk.")
                            .clicked()
                            && let Some(p) = file_dialog_in(eff_mtp_dir)
                                .add_filter("GGUF", &["gguf", "GGUF"])
                                .pick_file()
                        {
                            spec.mtp_draft_model_rel = p
                                .strip_prefix(eff_mtp_dir)
                                .map(|r| r.to_string_lossy().to_string())
                                .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        }
                        if ui
                            .button("Rescan")
                            .on_hover_text("Rescan MTP / Draft folder for .gguf files.")
                            .clicked()
                        {
                            *scanned_mtp = scan_gguf_models(eff_mtp_dir);
                        }
                        if ui
                            .button("Auto")
                            .on_hover_text("Auto-match the closest MTP / draft .gguf for this model.")
                            .clicked()
                            && let Some(best) =
                                suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mtp, false)
                        {
                            spec.mtp_draft_model_rel = best;
                        }
                        let sel_txt = if spec.mtp_draft_model_rel.trim().is_empty() {
                            "(Select MTP / draft .gguf...)"
                        } else {
                            spec.mtp_draft_model_rel.as_str()
                        };
                        egui::ComboBox::from_id_salt((id_salt, "mtp_draft_combo"))
                            .width(190.0)
                            .selected_text(sel_txt)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut spec.mtp_draft_model_rel,
                                    String::new(),
                                    "(None)",
                                );
                                for m in scanned_mtp.iter() {
                                    ui.selectable_value(&mut spec.mtp_draft_model_rel, m.clone(), m);
                                }
                            });
                    }
                },
            );

            ui.separator();

            property_row(
                ui,
                pal,
                "Flash Attention",
                Some("-fa"),
                "Enable Flash Attention for lower KV VRAM and faster long-context prefill.",
                |ui| {
                    egui::ComboBox::from_id_salt((id_salt, "fa"))
                        .selected_text(&spec.flash_attn)
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            for f in &llama_cfg.flash_attn {
                                ui.selectable_value(&mut spec.flash_attn, f.clone(), f);
                            }
                        });
                },
            );

            property_row(
                ui,
                pal,
                "Model Load Mode",
                Some("-lm"),
                "Controls mmap / direct-IO model loading behavior.",
                |ui| {
                    egui::ComboBox::from_id_salt((id_salt, "lm"))
                        .selected_text(&spec.load_mode)
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            for m in &llama_cfg.load_modes {
                                ui.selectable_value(&mut spec.load_mode, m.clone(), m);
                            }
                        });
                },
            );

            property_row_wide(
                ui,
                pal,
                "Batch / uBatch Size",
                Some("-b / -ub"),
                "Logical batch size and physical micro-batch size for prompt processing.",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.ubatch_size)
                            .range(64..=4096)
                            .speed(64)
                            .suffix(" tok"),
                    );
                    ui.label(egui::RichText::new("uBatch:").size(11.0).color(pal.muted));
                    ui.add(
                        egui::DragValue::new(&mut spec.batch_size)
                            .range(128..=8192)
                            .speed(128)
                            .suffix(" tok"),
                    );
                    ui.label(egui::RichText::new("Batch:").size(11.0).color(pal.muted));
                },
            );

            property_row_wide(
                ui,
                pal,
                "CPU Threads",
                Some("-t / -tb"),
                "Generation threads (-t) and batch/prefill threads (-tb, 0 = same as -t).",
                |ui| {
                    ui.add(egui::DragValue::new(&mut spec.threads_batch).range(0..=32));
                    ui.label(egui::RichText::new("Batch (-tb):").size(11.0).color(pal.muted));
                    ui.add(egui::DragValue::new(&mut spec.threads).range(1..=32));
                    ui.label(egui::RichText::new("Gen (-t):").size(11.0).color(pal.muted));
                },
            );

            property_row(
                ui,
                pal,
                "Jinja Chat Templates",
                Some("--jinja"),
                "Enable Jinja template evaluation for tool calling and structured thinking.",
                |ui| {
                    capsule_toggle(ui, pal, &mut spec.jinja);
                },
            );

            property_row(
                ui,
                pal,
                "Metrics Endpoint",
                Some("--metrics"),
                "Expose Prometheus /metrics endpoint on the server.",
                |ui| {
                    capsule_toggle(ui, pal, &mut spec.enable_metrics);
                },
            );

            property_row(
                ui,
                pal,
                "Log Verbosity",
                Some("-lv"),
                "Server log verbosity level (-1 = default).",
                |ui| {
                    ui.add(egui::DragValue::new(&mut spec.verbosity).range(-1..=4));
                },
            );

            property_row(
                ui,
                pal,
                "Server Timeout (s)",
                Some("--timeout"),
                "HTTP read/write timeout in seconds (0 = server default).",
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.server_timeout)
                            .range(0..=3600)
                            .speed(30)
                            .suffix(" s"),
                    );
                },
            );

            property_row_wide(
                ui,
                pal,
                "Extra / Custom Flags",
                None,
                "For llama_cpp: appended at the end. For custom engines: used verbatim with {model}, {ctx}, {host}, {port}, {addr}.",
                |ui| {
                    if !spec.extra_args.is_empty() && ui.button("Clear").clicked() {
                        spec.extra_args.clear();
                    }
                    if ui.button("Paste").clicked()
                        && let Some(clip) = runtime::read_from_clipboard()
                    {
                        let cleaned = clip.replace(['\r', '\n'], " ");
                        let trimmed = cleaned.trim();
                        if !trimmed.is_empty() {
                            if !spec.extra_args.trim().is_empty() && !spec.extra_args.ends_with(' ')
                            {
                                spec.extra_args.push(' ');
                            }
                            spec.extra_args.push_str(trimmed);
                        }
                    }
                    pasteable_singleline(
                        ui,
                        &mut spec.extra_args,
                        270.0,
                        "Extra CLI flags or full custom engine command...",
                    );
                },
            );

            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("Speed", c_speed), ("Quality", c_qual)],
                "For custom engines (RustingStrata), put the full flags in Extra / Custom Flags using {model}, {ctx}, and {addr}.",
            );
        },
    );

    // 4. OPTIONAL SAMPLERS & DRY
    let sampler_badge = if spec.use_custom_sampling {
        Some((
            "Active",
            if pal.is_light {
                egui::Color32::from_rgb(14, 124, 78)
            } else {
                egui::Color32::from_rgb(52, 211, 153)
            },
        ))
    } else {
        None
    };
    crate::ui::widgets::inspector_section_with_badge(
        ui,
        pal,
        (id_salt, "sec_samplers"),
        "4. Samplers & DRY (Optional \u{2014} Open WebUI Overrides When Set)",
        false,
        sampler_badge,
        |ui| {
            plain_help_row(
                ui,
                true,
                pal,
                &[("Quality", c_qual)],
                "Temp UP = creative, DOWN = factual. Pres/Rep Pen UP = avoids repetition (keep Pres=0 in Thinking mode). DRY breaks phrase loops in long stories.",
            );
            property_row(
                ui,
                pal,
                "Explicit Server Samplers",
                None,
                "ON sends explicit sampler flags; OFF lets server/OWU decide.",
                |ui| {
                    pill_switch(
                        ui,
                        &mut spec.use_custom_sampling,
                        "Samplers: ON",
                        "Samplers: Default",
                        edit_mode,
                        pal,
                        "ON sends explicit sampler flags; OFF lets server/OWU decide.",
                    );
                },
            );
            if spec.use_custom_sampling {
                property_row(ui, pal, "Temperature", Some("--temp"), "", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.temp)
                            .speed(0.05)
                            .range(0.0..=2.0),
                    );
                });
                property_row(ui, pal, "Min-P", Some("--min-p"), "", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.min_p)
                            .speed(0.01)
                            .range(0.0..=1.0),
                    );
                });
                property_row(ui, pal, "Top-P", Some("--top-p"), "", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.top_p)
                            .speed(0.01)
                            .range(0.0..=1.0),
                    );
                });
                property_row(ui, pal, "Top-K", Some("--top-k"), "", |ui| {
                    ui.add(egui::DragValue::new(&mut spec.top_k).range(0..=200));
                });
                property_row(
                    ui,
                    pal,
                    "Presence Penalty",
                    Some("--presence-penalty"),
                    "",
                    |ui| {
                        ui.add(
                            egui::DragValue::new(&mut spec.presence_penalty)
                                .speed(0.1)
                                .range(0.0..=2.0),
                        );
                    },
                );
                property_row(
                    ui,
                    pal,
                    "Repeat Penalty",
                    Some("--repeat-penalty"),
                    "",
                    |ui| {
                        ui.add(
                            egui::DragValue::new(&mut spec.repeat_penalty)
                                .speed(0.05)
                                .range(0.5..=2.0),
                        );
                    },
                );
                property_row(
                    ui,
                    pal,
                    "DRY Multiplier",
                    Some("--dry-multiplier"),
                    "",
                    |ui| {
                        ui.add(
                            egui::DragValue::new(&mut spec.dry_multiplier)
                                .speed(0.05)
                                .range(0.0..=3.0),
                        );
                    },
                );
                property_row(ui, pal, "DRY Base", Some("--dry-base"), "", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut spec.dry_base)
                            .speed(0.05)
                            .range(1.0..=4.0),
                    );
                });
                property_row(
                    ui,
                    pal,
                    "DRY Allowed Length",
                    Some("--dry-allowed-length"),
                    "",
                    |ui| {
                        ui.add(egui::DragValue::new(&mut spec.dry_allowed_length).range(1..=10));
                    },
                );
            }
        },
    );

    if !llama_cfg.sections.is_empty() {
        render_live_sections(
            ui,
            spec,
            "llama_cpp",
            &llama_cfg.sections,
            &[],
            &model_caps,
            show_all_caps,
            edit_mode,
            show_hints,
            is_light,
            pal,
            id_salt,
        );
    }
    render_engine_schemas_footer(ui, pal);
}

