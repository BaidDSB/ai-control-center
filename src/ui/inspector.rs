use super::theme::{
    file_dialog_in, pasteable_singleline, pill_switch, plain_help_row, UiPalette,
};
use super::widgets::{
    capsule_toggle, capsule_toggle_labeled, ghost_badge, inspector_section, property_row,
    property_row_wide, recessed_subcard,
    vram_budget_bar,
};
use crate::config::{
    estimate_profile_vram, probe_gguf_header, scan_gguf_models, scan_models_for_extensions,
    suggest_matching_aux_gguf, EngineModelFormat, EngineOptionSpec, EngineSchema, GgufInfo,
    LiveEngineOption, LiveEngineSection, ModelDirs, ModelProfile, ModelSpec, ProfileRpcPolicy,
    RpcFallbackPolicy,
};
use crate::runtime;
use eframe::egui;
use std::collections::HashMap;

fn hint_tag_colors(is_light: bool) -> (egui::Color32, egui::Color32, egui::Color32, egui::Color32) {
    if is_light {
        (
            egui::Color32::from_rgb(37, 99, 200),
            egui::Color32::from_rgb(14, 124, 78),
            egui::Color32::from_rgb(168, 98, 8),
            egui::Color32::from_rgb(126, 58, 198),
        )
    } else {
        (
            egui::Color32::from_rgb(96, 165, 250),
            egui::Color32::from_rgb(52, 211, 153),
            egui::Color32::from_rgb(251, 191, 36),
            egui::Color32::from_rgb(192, 132, 252),
        )
    }
}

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
        ui.add_space(4.0);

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
            if edit_mode {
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
            }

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
                                    for choice in &llama_cfg.reasoning_efforts {
                                        let lbl = match choice.as_str() {
                                            "xhigh" => "xhigh (Deepest)",
                                            "medium" => "medium (Balanced)",
                                            "low" => "low (Fast)",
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
                _ => {
                    property_row(
                        ui,
                        pal,
                        "Reasoning Mode",
                        None,
                        "Unlock Edit Mode to change Reasoning Family if this model supports thinking.",
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new("Pure Instruct")
                                        .size(11.5)
                                        .color(pal.muted),
                                )
                                .selectable(false),
                            );
                        },
                    );
                }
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
                            for choice in &llama_cfg.spec_types {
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
    super::widgets::inspector_section_with_badge(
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
            edit_mode,
            show_hints,
            is_light,
            pal,
            id_salt,
        );
    }
    render_engine_schemas_footer(ui, pal);
}

#[allow(clippy::too_many_arguments)]
fn render_live_sections(
    ui: &mut egui::Ui,
    spec: &mut ModelSpec,
    schema_id: &str,
    sections: &[LiveEngineSection],
    probed_flags: &[String],
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    id_salt: &str,
) {
    let (c_vram, c_speed, c_qual, c_ram) = hint_tag_colors(is_light);
    let search_q = super::widgets::active_inspector_search_query(ui.ctx());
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
                super::widgets::matches_inspector_search_text(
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
        super::widgets::inspector_section_with_badge(
            ui,
            pal,
            (id_salt, schema_id, "sec", sidx),
            &sec.title,
            sec.default_open,
            sec_badge,
            |ui| {
                for opt in visible_opts {
                    if !search_q.is_empty() {
                        super::widgets::record_inspector_search_hit(ui.ctx());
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
                    super::widgets::property_row_unfiltered(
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
                                if super::widgets::segmented_toggle(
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
                                egui::ComboBox::from_id_salt((
                                    id_salt,
                                    schema_id,
                                    "opt",
                                    &opt.key,
                                ))
                                .selected_text(&cur)
                                .width(175.0)
                                .show_ui(ui, |ui| {
                                    for choice in &opt.options {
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

fn render_engine_schemas_footer(ui: &mut egui::Ui, pal: UiPalette) {
    ui.add_space(4.0);
    recessed_subcard(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button("Edit engine_schemas.toml")
                .on_hover_text(format!(
                    "Open {} to edit/add any flag, dropdown option, or preset without recompiling.",
                    crate::config::default_engine_schemas_path().display()
                ))
                .clicked()
            {
                crate::config::open_engine_schemas_in_editor();
            }
            if ui
                .small_button("Reload Schemas")
                .on_hover_text("Re-read engine_schemas.toml live (no restart needed).")
                .clicked()
            {
                crate::config::reload_default_engine_schemas();
            }
            if ui
                .small_button("Reset Defaults")
                .on_hover_text(
                    "Regenerate engine_schemas.toml from built-in defaults (backs up current file to .toml.bak).",
                )
                .clicked()
            {
                crate::config::reset_default_engine_schemas();
            }
            let st = crate::config::last_engine_schemas_status();
            if !st.is_empty() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(st)
                            .size(10.0)
                            .monospace()
                            .color(pal.muted),
                    )
                    .selectable(false),
                );
            }
        });
    });
}

fn cached_models_for_format(
    ui: &egui::Ui,
    models_dir: &str,
    format: EngineModelFormat,
    scanned_gguf: &[String],
    force_rescan: bool,
) -> Vec<String> {
    if format == EngineModelFormat::Gguf {
        return scanned_gguf.to_vec();
    }
    let cache_id = ui.make_persistent_id(("cc_fmt_scan_cache", models_dir, format.label()));
    if !force_rescan
        && let Some(cached) = ui.ctx().data(|d| d.get_temp::<Vec<String>>(cache_id))
    {
        return cached;
    }
    let scanned = scan_models_for_extensions(models_dir, format.extensions());
    ui.ctx()
        .data_mut(|d| d.insert_temp(cache_id, scanned.clone()));
    scanned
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
    id_salt: &str,
    trigger_save_msg: &mut Option<String>,
) {
    let live = crate::config::get_live_engine_schema(schema.schema_id);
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
            if !live.supports_rpc {
                ghost_badge(ui, pal, pal.muted, "LAN RPC: Local Only");
            }
            if !probed_flags.is_empty() {
                ghost_badge(ui, pal, ok_col, &format!("Probed: {} flags", probed_flags.len()));
            }
        });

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

        if !live.presets.is_empty() {
            ui.add_space(4.0);
            property_row_wide(
                ui,
                pal,
                "Quick Presets",
                None,
                "One-click tuning presets loaded from engine_schemas.toml.",
                |ui| {
                    if let Some(reset_p) = live.presets.iter().find(|p| p.reset_others)
                        && ui
                            .add(egui::Button::new(egui::RichText::new("Reset").size(11.0)))
                            .on_hover_text(&reset_p.tooltip)
                            .clicked()
                        && live.apply_preset(&reset_p.id, &mut spec.engine_opts)
                    {
                        *trigger_save_msg = Some(format!("Applied preset: {}", reset_p.label));
                    }
                    if live.presets.iter().any(|p| !p.reset_others) {
                        let mut chosen: Option<(String, String)> = None;
                        egui::ComboBox::from_id_salt((
                            id_salt,
                            schema.schema_id,
                            "quick_presets_combo",
                        ))
                        .selected_text("Choose preset...")
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for preset in &live.presets {
                                if preset.reset_others {
                                    continue;
                                }
                                if ui
                                    .selectable_label(false, &preset.label)
                                    .on_hover_text(&preset.tooltip)
                                    .clicked()
                                {
                                    chosen = Some((preset.id.clone(), preset.label.clone()));
                                }
                            }
                        });
                        if let Some((pid, plabel)) = chosen
                            && live.apply_preset(&pid, &mut spec.engine_opts)
                        {
                            *trigger_save_msg = Some(format!("Applied preset: {plabel}"));
                        }
                    }
                },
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

    ui.add_space(6.0);

    // Dynamic Engine Schema Sections (100% from engine_schemas.toml)
    render_live_sections(
        ui,
        spec,
        &live.schema_id,
        &live.sections,
        probed_flags,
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
}#[allow(clippy::too_many_arguments)]
pub(crate) fn render_advanced_inspector(
    ui: &mut egui::Ui,
    prof: &mut ModelProfile,
    schema: &EngineSchema,
    probed_flags: &[String],
    edit_mode: bool,
    show_hints: bool,
    is_light: bool,
    pal: UiPalette,
    models_dir: &str,
    mmproj_dir: &str,
    mtp_dir: &str,
    sec_rpc_ep: Option<&str>,
    scanned_models: &mut Vec<String>,
    gguf_cache: &mut HashMap<String, GgufInfo>,
    trigger_save_msg: &mut Option<String>,
) {
    let mdirs = ModelDirs {
        models: models_dir,
        mmproj: mmproj_dir,
        mtp: mtp_dir,
    };
    let (c_vram, _c_speed, c_qual, _c_ram) = hint_tag_colors(is_light);
    let prev_top = (
        prof.single.model_rel_path.clone(),
        prof.single.use_alias,
        prof.single.alias.clone(),
        prof.single.ctx_size,
        prof.port,
    );

    if edit_mode {
        ui.horizontal_wrapped(|ui| {
            ui.label("GGUF File:");
            let prev = prof.single.model_rel_path.clone();
            egui::ComboBox::from_id_salt("adv_gguf_combo")
                .width(265.0)
                .selected_text(&prof.single.model_rel_path)
                .show_ui(ui, |ui| {
                    for m in scanned_models.iter() {
                        ui.selectable_value(&mut prof.single.model_rel_path, m.clone(), m);
                    }
                });
            if prof.single.model_rel_path != prev {
                *trigger_save_msg = Some(format!("Updated GGUF file to '{}'.", prof.single.model_rel_path));
            }
            if ui.button("Rescan").clicked() {
                *scanned_models = scan_gguf_models(models_dir);
                gguf_cache.clear();
            }
            if ui.button("Pick...").clicked()
                && let Some(p) = file_dialog_in(models_dir)
                    .add_filter("GGUF", &["gguf", "GGUF"])
                    .pick_file()
                {
                    prof.single.model_rel_path = p
                        .strip_prefix(models_dir)
                        .map(|r| r.to_string_lossy().to_string())
                        .unwrap_or_else(|_| p.to_string_lossy().to_string());
                    gguf_cache.remove(&format!("{models_dir}::{}", prof.single.model_rel_path));
                    *trigger_save_msg = Some(format!("Linked GGUF '{}'.", prof.single.model_rel_path));
                }
        });
        ui.horizontal_wrapped(|ui| {
            capsule_toggle_labeled(ui, pal, &mut prof.single.use_alias, "OWU Alias");
            pasteable_singleline(ui, &mut prof.single.alias, 180.0, "");
            ui.label("Context ({ctx}):");
            ui.add(egui::DragValue::new(&mut prof.single.ctx_size).range(2048..=1_048_576).speed(1024));
            ui.label("Direct Port:");
            ui.add(egui::DragValue::new(&mut prof.port).range(1024..=65535));
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("GGUF: {}", prof.single.model_rel_path)).strong());
            ui.separator();
            ui.label("Ctx ({ctx}):");
            ui.add(egui::DragValue::new(&mut prof.single.ctx_size).range(2048..=1_048_576).speed(1024));
        });
    }

    let top_changed = prof.single.model_rel_path != prev_top.0
        || prof.single.use_alias != prev_top.1
        || prof.single.alias != prev_top.2
        || prof.single.ctx_size != prev_top.3
        || prof.port != prev_top.4;
    if top_changed && schema.schema_id != "generic_custom" {
        let new_model = prof.single.model_rel_path.clone();
        let new_use_alias = prof.single.use_alias;
        let new_alias = prof.single.alias.clone();
        let new_ctx = prof.single.ctx_size;
        let new_port = prof.port;
        if !prof.manual_flags.trim().is_empty() {
            prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
        }
        prof.single.model_rel_path = new_model;
        prof.single.use_alias = new_use_alias;
        prof.single.alias = new_alias;
        prof.single.ctx_size = new_ctx;
        prof.port = new_port;
        let eff_rpc = if schema.supports_rpc && prof.single.use_rpc {
            sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
        } else {
            None
        };
        prof.manual_flags =
            prof.generate_manual_template_for_schema(schema, mdirs, eff_rpc, probed_flags);
    }

    let cache_key = format!("{models_dir}::{}", prof.single.model_rel_path);
    let ginfo = gguf_cache
        .entry(cache_key)
        .or_insert_with(|| probe_gguf_header(models_dir, &prof.single.model_rel_path))
        .clone();
    if ginfo.valid {
        let layers_txt = ginfo.block_count.map(|b| format!("{b} layers")).unwrap_or_default();
        let ctx_txt = ginfo.context_length.map(|c| format!("native {c}")).unwrap_or_default();
        let exp_txt = ginfo.expert_count.map(|e| format!(" | {e} MoE experts")).unwrap_or_default();
        let hdr_col = if edit_mode { pal.edit_hl } else { pal.accent };
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!(
                    "GGUF Info (Cached): {:.1} GB | Arch: {} | {} | {}{}",
                    ginfo.file_size_gb, ginfo.arch, layers_txt, ctx_txt, exp_txt
                ))
                .size(11.0)
                .color(hdr_col),
            )
            .selectable(false),
        );
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Manual CLI Flags (Raw Override):").strong().color(pal.text));
        if ui
            .button("Pull From Simple")
            .on_hover_text("Re-format box with flags generated from Simple Mode controls and Extra Args.")
            .clicked()
        {
            let eff_rpc = if prof.single.use_rpc {
                sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
            } else {
                None
            };
            prof.manual_flags = prof.generate_manual_template_with_dirs(mdirs, eff_rpc);
        }
        if ui.button("Paste").on_hover_text("Paste flags from clipboard and sync into Simple Mode.").clicked()
            && let Some(clip) = runtime::read_from_clipboard()
        {
            let cleaned = clip.replace(['\r', '\n'], " ");
            let trimmed = cleaned.trim();
            if !trimmed.is_empty() {
                if !prof.manual_flags.trim().is_empty() && !prof.manual_flags.ends_with(' ') {
                    prof.manual_flags.push(' ');
                }
                prof.manual_flags.push_str(trimmed);
                prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
            }
        }
        if !prof.manual_flags.is_empty() && ui.button("Clear").clicked() {
            prof.manual_flags.clear();
            prof.single.extra_args.clear();
        }
        pill_switch(
            ui,
            &mut prof.single.disable_cuda_pinned,
            "No CUDA Pinned: ON",
            "No CUDA Pinned: OFF",
            edit_mode,
            pal,
            "Sets GGML_CUDA_NO_PINNED=1 for this run.",
        );
    });

    plain_help_row(
        ui,
        show_hints,
        pal,
        &[("Placeholders", c_vram)],
        "Use {model}, {ctx}, {host}, {port}, {addr}. Use {port} or {addr} so llama-swap Routing Sets work without port conflicts. Unsaved edits run as temporary tests until you click Save Changes.",
    );

    ui.add_space(4.0);
    egui::Frame::new()
        .fill(pal.code_bg)
        .stroke(egui::Stroke::new(
            1.0,
            if edit_mode { pal.edit_hl } else { pal.card_border },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            let te_resp = ui.add(
                egui::TextEdit::multiline(&mut prof.manual_flags)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Type any CLI flags here... e.g. -m {model} -c {ctx} -ngl 99 -fa on --host {host} --port {port}")
                    .desired_width(f32::INFINITY)
                    .desired_rows(9),
            );
            if te_resp.changed() || te_resp.lost_focus() {
                if prof.manual_flags.trim().is_empty() {
                    prof.single.extra_args.clear();
                } else {
                    prof.sync_simple_from_manual_flags_for_schema(schema, mdirs);
                }
            }
        });

    if !schema.uses_llama_cpp_inspector {
        return;
    }

    ui.add_space(8.0);
    let prev_samp = (
        prof.single.use_custom_sampling,
        prof.single.temp.to_bits(),
        prof.single.min_p.to_bits(),
        prof.single.top_p.to_bits(),
        prof.single.top_k,
        prof.single.presence_penalty.to_bits(),
        prof.single.repeat_penalty.to_bits(),
        prof.single.dry_multiplier.to_bits(),
        prof.single.dry_base.to_bits(),
        prof.single.dry_allowed_length,
    );
    egui::CollapsingHeader::new("Temperature, Samplers & DRY (Synced with flags above)")
        .default_open(true)
        .show(ui, |ui| {
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("Samplers", c_qual)],
                "If Samplers is ON and you did not manually type --temp above, these values are appended automatically.",
            );
            ui.horizontal_wrapped(|ui| {
                pill_switch(
                    ui,
                    &mut prof.single.use_custom_sampling,
                    "Samplers: ON",
                    "Samplers: Default",
                    edit_mode,
                    pal,
                    "ON appends sampler flags below; OFF uses engine/OWU defaults or whatever you typed manually.",
                );
                if prof.single.use_custom_sampling {
                    ui.label("Temp:");
                    ui.add(egui::DragValue::new(&mut prof.single.temp).speed(0.05).range(0.0..=2.0));
                    ui.label("Min-P:");
                    ui.add(egui::DragValue::new(&mut prof.single.min_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-P:");
                    ui.add(egui::DragValue::new(&mut prof.single.top_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-K:");
                    ui.add(egui::DragValue::new(&mut prof.single.top_k).range(0..=200));
                }
            });
            if prof.single.use_custom_sampling {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pres Pen:");
                    ui.add(egui::DragValue::new(&mut prof.single.presence_penalty).speed(0.1).range(0.0..=2.0));
                    ui.label("Rep Pen:");
                    ui.add(egui::DragValue::new(&mut prof.single.repeat_penalty).speed(0.05).range(0.5..=2.0));
                    ui.label("DRY Mult:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_multiplier).speed(0.05).range(0.0..=3.0));
                    ui.label("DRY Base:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_base).speed(0.05).range(1.0..=4.0));
                    ui.label("DRY Len:");
                    ui.add(egui::DragValue::new(&mut prof.single.dry_allowed_length).range(1..=10));
                });
            }
        });

    let cur_samp = (
        prof.single.use_custom_sampling,
        prof.single.temp.to_bits(),
        prof.single.min_p.to_bits(),
        prof.single.top_p.to_bits(),
        prof.single.top_k,
        prof.single.presence_penalty.to_bits(),
        prof.single.repeat_penalty.to_bits(),
        prof.single.dry_multiplier.to_bits(),
        prof.single.dry_base.to_bits(),
        prof.single.dry_allowed_length,
    );
    if cur_samp != prev_samp && prof.effective_engine_kind() != "custom" {
        let saved_use = prof.single.use_custom_sampling;
        let saved_temp = prof.single.temp;
        let saved_min_p = prof.single.min_p;
        let saved_top_p = prof.single.top_p;
        let saved_top_k = prof.single.top_k;
        let saved_pres = prof.single.presence_penalty;
        let saved_rep = prof.single.repeat_penalty;
        let saved_dry_m = prof.single.dry_multiplier;
        let saved_dry_b = prof.single.dry_base;
        let saved_dry_l = prof.single.dry_allowed_length;
        if !prof.manual_flags.trim().is_empty() {
            prof.sync_simple_from_manual_flags_with_dirs(mdirs);
        }
        prof.single.use_custom_sampling = saved_use;
        prof.single.temp = saved_temp;
        prof.single.min_p = saved_min_p;
        prof.single.top_p = saved_top_p;
        prof.single.top_k = saved_top_k;
        prof.single.presence_penalty = saved_pres;
        prof.single.repeat_penalty = saved_rep;
        prof.single.dry_multiplier = saved_dry_m;
        prof.single.dry_base = saved_dry_b;
        prof.single.dry_allowed_length = saved_dry_l;
        let eff_rpc = if prof.single.use_rpc {
            sec_rpc_ep.or_else(|| prof.single.legacy_rpc_opt())
        } else {
            None
        };
        prof.manual_flags = prof.generate_manual_template_with_dirs(mdirs, eff_rpc);
    }
}
fn format_ctx_preset_label(val: u32) -> String {
    if val >= 1024 && val.is_multiple_of(1024) {
        format!("{}k ({val})", val / 1024)
    } else {
        val.to_string()
    }
}

fn parse_custom_ctx_input(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().to_ascii_lowercase().replace([',', '_', ' '], "");
    if trimmed.is_empty() {
        return None;
    }
    let val = if let Some(num) = trimmed.strip_suffix('k') {
        num.parse::<u32>().ok()?.checked_mul(1024)?
    } else {
        trimmed.parse::<u32>().ok()?
    };
    Some(val.clamp(512, 1_048_576))
}

/// Right-aligned Context Size dropdown with "Custom..." at the end that reveals a typeable input box to its left.
fn render_context_size_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    ctx_size: &mut u32,
    presets: &[u32],
    tooltip: &str,
) {
    let custom_id = ui.make_persistent_id((id_salt, "ctx_custom_mode"));
    let buf_id = ui.make_persistent_id((id_salt, "ctx_custom_buf"));
    let last_id = ui.make_persistent_id((id_salt, "ctx_custom_last"));

    let mut custom_mode = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(custom_id).unwrap_or(false));
    let mut buf = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(buf_id).unwrap_or_else(|| ctx_size.to_string()));
    let last_val = ui.ctx().data_mut(|d| d.get_temp::<u32>(last_id));

    if last_val != Some(*ctx_size) {
        buf = ctx_size.to_string();
        if presets.contains(ctx_size) {
            custom_mode = false;
        }
    }

    let is_custom = custom_mode || !presets.contains(ctx_size);
    let sel_text = if is_custom {
        "Custom".to_string()
    } else {
        format_ctx_preset_label(*ctx_size)
    };

    // Rendered FIRST inside right_to_left so the dropdown stays pinned on the right edge
    egui::ComboBox::from_id_salt((id_salt, "ctx_dropdown"))
        .width(136.0)
        .selected_text(sel_text)
        .show_ui(ui, |ui| {
            for &p in presets {
                if ui
                    .selectable_label(!is_custom && *ctx_size == p, format_ctx_preset_label(p))
                    .clicked()
                {
                    *ctx_size = p;
                    custom_mode = false;
                    buf = p.to_string();
                }
            }
            ui.separator();
            if ui.selectable_label(is_custom, "Custom...").clicked() {
                custom_mode = true;
                buf = ctx_size.to_string();
            }
        });

    // Appears cleanly to the LEFT of the dropdown when Custom is active
    if is_custom {
        let mut resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .desired_width(92.0)
                .hint_text("e.g. 49152 or 48k"),
        );
        if !tooltip.is_empty() {
            resp = resp.on_hover_text(tooltip);
        }
        if resp.changed()
            && let Some(parsed) = parse_custom_ctx_input(&buf)
        {
            *ctx_size = parsed;
        }
        if resp.lost_focus() {
            if let Some(parsed) = parse_custom_ctx_input(&buf) {
                *ctx_size = parsed;
            }
            buf = ctx_size.to_string();
        }
    }

    ui.ctx().data_mut(|d| {
        d.insert_temp(custom_id, custom_mode);
        d.insert_temp(buf_id, buf);
        d.insert_temp(last_id, *ctx_size);
    });
}