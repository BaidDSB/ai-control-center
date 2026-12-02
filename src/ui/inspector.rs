use super::theme::{file_dialog_in, pasteable_singleline, pill_switch, plain_help_row, UiPalette};
use crate::config::{
    estimate_profile_vram, probe_gguf_header, scan_gguf_models, scan_models_for_extensions,
    suggest_matching_aux_gguf, EngineModelFormat, EngineOptionKind, EngineOptionSpec, EngineSchema,
    GgufInfo, ModelDirs, ModelProfile, ModelSpec, ProfileRpcPolicy, RpcFallbackPolicy,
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

    if edit_mode {
        ui.horizontal_wrapped(|ui| {
            ui.label("GGUF File:");
            let prev_model = spec.model_rel_path.clone();
            egui::ComboBox::from_id_salt((id_salt, "gguf_combo"))
                .width(305.0)
                .selected_text(&spec.model_rel_path)
                .show_ui(ui, |ui| {
                    for m in scanned_models.iter() {
                        ui.selectable_value(&mut spec.model_rel_path, m.clone(), m);
                    }
                });
            if spec.model_rel_path != prev_model {
                *trigger_save_msg = Some(format!("Updated GGUF file to '{}'.", spec.model_rel_path));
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
                    spec.model_rel_path = p
                        .strip_prefix(models_dir)
                        .map(|r| r.to_string_lossy().to_string())
                        .unwrap_or_else(|_| p.to_string_lossy().to_string());
                    gguf_cache.remove(&format!("{models_dir}::{}", spec.model_rel_path));
                    *trigger_save_msg = Some(format!("Linked GGUF '{}'.", spec.model_rel_path));
                }
        });

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut spec.use_alias, "OWU Alias (--alias):")
                .on_hover_text("Sets the model ID shown in Open WebUI & llama-swap routing.");
            pasteable_singleline(ui, &mut spec.alias, 195.0, "");
            ui.label("Direct Port:");
            ui.add(egui::DragValue::new(port_val).range(1024..=65535))
                .on_hover_text("Local TCP port for direct single-profile launch (Routing Sets use the global API port).");
        });
    } else {
        ui.label(egui::RichText::new(format!("GGUF: {}", spec.model_rel_path)).strong());
    }

    // VISION PROJECTOR (mmproj) CHECKBOX & FILE PICKER
    ui.horizontal_wrapped(|ui| {
        let mm_tip = "Enable multimodal/vision support (--mmproj <path>). Set a dedicated mmproj folder in Edit Mode -> SETUP (blank uses Models Folder).";
        if ui
            .checkbox(&mut spec.use_mmproj, "Use mmproj (--mmproj)")
            .on_hover_text(mm_tip)
            .changed()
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
            let sel_txt = if spec.mmproj_rel_path.trim().is_empty() {
                "(Select mmproj .gguf...)"
            } else {
                spec.mmproj_rel_path.as_str()
            };
            egui::ComboBox::from_id_salt((id_salt, "mmproj_combo"))
                .width(265.0)
                .selected_text(sel_txt)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut spec.mmproj_rel_path, String::new(), "(None)");
                    for m in scanned_mmproj.iter() {
                        ui.selectable_value(&mut spec.mmproj_rel_path, m.clone(), m);
                    }
                });
            if ui
                .button("Auto")
                .on_hover_text("Auto-match the closest mmproj .gguf for this model.")
                .clicked()
                && let Some(best) =
                    suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mmproj, true)
            {
                spec.mmproj_rel_path = best;
            }
            if ui
                .button("Rescan")
                .on_hover_text("Rescan mmproj folder for .gguf files.")
                .clicked()
            {
                *scanned_mmproj = scan_gguf_models(eff_mm_dir);
            }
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
        }
    });

    // CACHED GGUF HEADER PROBE
    let cache_key = format!("{models_dir}::{}", spec.model_rel_path);
    let ginfo = gguf_cache
        .entry(cache_key)
        .or_insert_with(|| probe_gguf_header(models_dir, &spec.model_rel_path))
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

        if let Some(est) = estimate_profile_vram(&ginfo, spec) {
            let approx = if est.is_approximate { "~" } else { "" };
            let ram_part = if est.total_ram_offload_gb >= 0.05 {
                format!(" | Est. RAM offload: {:.1} GB", est.total_ram_offload_gb)
            } else {
                String::new()
            };
            let (fit_tag, fit_col) = if let Some(vram_mib) = local_vram_mib.filter(|&m| m > 0) {
                let cap_gb = vram_mib as f64 / 1024.0;
                let ratio = est.total_vram_gb / cap_gb;
                if ratio > 0.98 {
                    if spec.use_rpc {
                        (format!(" [>{cap_gb:.1} GB local — using RPC pool]"), c_vram)
                    } else {
                        (
                            format!(" [Exceeds {:.1} GB local VRAM]", cap_gb),
                            if is_light {
                                egui::Color32::from_rgb(185, 28, 28)
                            } else {
                                egui::Color32::from_rgb(248, 113, 113)
                            },
                        )
                    }
                } else if ratio > 0.85 {
                    (format!(" [Tight on {:.1} GB GPU]", cap_gb), c_qual)
                } else {
                    (format!(" [Fits {:.1} GB GPU]", cap_gb), c_speed)
                }
            } else {
                (String::new(), pal.muted)
            };

            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Pre-Launch Est. VRAM: {approx}{:.1} GB (Weights {:.1} + KV {:.1} + Buf {:.1}){ram_part}{fit_tag}",
                        est.total_vram_gb, est.weights_vram_gb, est.kv_cache_gb, est.overhead_gb
                    ))
                    .size(11.0)
                    .color(fit_col),
                )
                .selectable(false),
            );
        }
    }

    ui.add_space(4.0);

    // 1. HARDWARE & VRAM SPLIT
    egui::CollapsingHeader::new("1. Hardware, VRAM Split & MoE Cache")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let ngl_tip = "GPU Layers (-ngl): How many transformer blocks sit in GPU VRAM.\nUP: Faster tok/s, uses more VRAM.\nDOWN: Frees VRAM for bigger context.";
                ui.label("GPU Layers (-ngl):").on_hover_text(ngl_tip);
                egui::ComboBox::from_id_salt((id_salt, "ngl"))
                    .selected_text(&spec.ngl_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.ngl_mode, "auto".to_string(), "auto");
                        ui.selectable_value(&mut spec.ngl_mode, "custom".to_string(), "custom");
                    });
                if spec.ngl_mode == "custom" {
                    ui.add(egui::DragValue::new(&mut spec.ngl_layers).range(0..=999))
                        .on_hover_text(ngl_tip);
                }
                ui.separator();
                let fit_tip = "Auto-Fit (-fit): Automatic VRAM balancer.\nON: Protects against OOM.\nOFF: Strict mode — obeys exact -c and -ngl.";
                ui.label("Auto-Fit (-fit):").on_hover_text(fit_tip);
                egui::ComboBox::from_id_salt((id_salt, "fit"))
                    .selected_text(&spec.fit_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.fit_mode, "default".to_string(), "default");
                        ui.selectable_value(&mut spec.fit_mode, "on".to_string(), "on (Protect VRAM)");
                        ui.selectable_value(&mut spec.fit_mode, "off".to_string(), "off (Strict)");
                    });
                if spec.fit_mode == "on" {
                    ui.label("Margin (MiB):").on_hover_text(fit_tip);
                    ui.add(egui::DragValue::new(&mut spec.fit_target_mib).range(256..=4096).speed(64))
                        .on_hover_text(fit_tip);
                }
            });
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("Speed", c_speed)],
                "GPU Layers (-ngl): UP = faster tok/s + more VRAM; DOWN = less VRAM + slower RAM compute. Auto-Fit OFF locks exact context.",
            );

            ui.horizontal_wrapped(|ui| {
                let moe_tip = "MoE CPU Offload: Keeps attention/shared layers on GPU while moving routed MoE experts to system RAM.";
                pill_switch(ui, &mut spec.moe_enabled, "MoE Offload: ON", "MoE Offload: OFF", edit_mode, pal, moe_tip);
                if spec.moe_enabled {
                    pill_switch(
                        ui,
                        &mut spec.all_moe_cpu,
                        "All CPU (-cmoe)",
                        "Layer Count",
                        edit_mode,
                        pal,
                        "All MoE on CPU (-cmoe) vs exact --n-cpu-moe count.",
                    );
                    if !spec.all_moe_cpu {
                        ui.label("CPU Layers:").on_hover_text(moe_tip);
                        ui.add(egui::DragValue::new(&mut spec.n_cpu_moe).range(1..=99))
                            .on_hover_text(moe_tip);
                    }
                    let cache_tip = "MoE Expert Cache (--moe-cache-mib): Dynamic VRAM cache for hottest MoE experts (0 = off).";
                    ui.label("Cache (MiB):").on_hover_text(cache_tip);
                    ui.add(egui::DragValue::new(&mut spec.moe_cache_mib).range(0..=6144).speed(64))
                        .on_hover_text(cache_tip);

                    if spec.moe_cache_mib > 0 {
                        let share_tip = "MoE CPU Share (--moe-cache-cpu-share): Fraction of cache misses computed by CPU instead of PCIe upload (0.00 to 1.00).";
                        ui.label("CPU Share:").on_hover_text(share_tip);
                        ui.add(
                            egui::DragValue::new(&mut spec.moe_cache_cpu_share)
                                .range(0.0..=1.0)
                                .speed(0.05)
                                .fixed_decimals(2),
                        )
                        .on_hover_text(share_tip);
                    }
                }
            });
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("Speed", c_speed)],
                "MoE Offload: --n-cpu-moe UP = more VRAM free (offloads MoE layers to RAM). Expert Cache MiB UP = higher hit rate until VRAM limit.",
            );

            ui.horizontal_wrapped(|ui| {
                ui.label("Dense CPU FFN (-ncffn):");
                ui.add(egui::DragValue::new(&mut spec.n_cpu_ffn).range(0..=99));
                ui.separator();
                pill_switch(
                    ui,
                    &mut spec.disable_cuda_pinned,
                    "No CUDA Pinned: ON",
                    "No CUDA Pinned: OFF",
                    edit_mode,
                    pal,
                    "Sets GGML_CUDA_NO_PINNED=1 for this server process only.",
                );
                ui.separator();
                pill_switch(
                    ui,
                    &mut spec.use_rpc,
                    "RPC: ON",
                    "RPC: OFF",
                    edit_mode,
                    pal,
                    "Pools remote GPU VRAM from the centralized Secondary Node configured in Setup. Auto policy falls back locally in 120ms if the node is off.",
                );
                if spec.use_rpc {
                    if let Some(ep) = secondary_rpc_ep {
                        ui.label(
                            egui::RichText::new(format!("-> {ep}"))
                                .size(11.5)
                                .color(c_vram),
                        )
                        .on_hover_text("Endpoint managed in Edit Mode -> Setup -> Secondary Node (LAN / RPC).");
                    } else {
                        ui.label(
                            egui::RichText::new("No Secondary Node enabled (set in Setup)")
                                .size(11.0)
                                .color(c_qual),
                        )
                        .on_hover_text("Enable Edit Mode -> Setup -> Secondary Node (LAN / RPC) to set Host/IP and RPC Port.");
                    }
                } else if let Some(partner) = paired_rpc_partner_name {
                    let pair_col = if is_light {
                        egui::Color32::from_rgb(8, 120, 145)
                    } else {
                        egui::Color32::from_rgb(34, 211, 238)
                    };
                    ui.label(
                        egui::RichText::new(format!("\u{21C4} Paired Local Twin for: {partner}"))
                            .size(11.0)
                            .strong()
                            .color(pair_col),
                    )
                    .on_hover_text("When the Secondary RPC node is offline, launching the paired RPC profile automatically falls back to this local profile.");
                }
            });
            if spec.use_rpc {
                let mut cur_pol = spec.rpc_policy.unwrap_or(match rpc_fallback {
                    RpcFallbackPolicy::Auto => ProfileRpcPolicy::Auto,
                    RpcFallbackPolicy::Strict => ProfileRpcPolicy::Strict,
                });
                let prev_pol = cur_pol;
                ui.horizontal_wrapped(|ui| {
                    ui.label("RPC Policy:");
                    egui::ComboBox::from_id_salt((id_salt, "rpc_policy_combo"))
                        .width(190.0)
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
                    if cur_pol != prev_pol {
                        spec.rpc_policy = Some(cur_pol);
                    }

                    if cur_pol == ProfileRpcPolicy::PairedFallback {
                        ui.label("Local Twin:");
                        let sel_label = local_twin_candidates
                            .iter()
                            .find(|(id, _)| id == &spec.rpc_fallback_profile_id)
                            .map(|(_, lbl)| lbl.as_str())
                            .unwrap_or("(Select local non-RPC profile...)");
                        egui::ComboBox::from_id_salt((id_salt, "rpc_twin_combo"))
                            .width(225.0)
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
                        if let Some((_, twin_lbl)) = local_twin_candidates
                            .iter()
                            .find(|(id, _)| id == &spec.rpc_fallback_profile_id)
                        {
                            let pair_col = if is_light {
                                egui::Color32::from_rgb(14, 124, 78)
                            } else {
                                egui::Color32::from_rgb(52, 211, 153)
                            };
                            ui.label(
                                egui::RichText::new(format!("\u{21C4} {twin_lbl}"))
                                    .size(11.0)
                                    .strong()
                                    .color(pair_col),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Pick a non-RPC twin to pair")
                                    .size(11.0)
                                    .color(c_qual),
                            );
                        }
                    }
                });
            }
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("VRAM", c_vram), ("RAM", c_ram)],
                "Dense FFN UP = frees VRAM on dense models. No CUDA Pinned ON = prevents Shared GPU spikes on Windows. RPC ON = pools remote GPU VRAM over LAN.",
            );
        });

    // 2. CONTEXT & KV CACHE COMPRESSION
    egui::CollapsingHeader::new("2. Context & Memory Compression (KV Cache)")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let ctx_tip = "Context Size (-c): Total conversation memory in tokens. Also replaces {ctx} in custom engines like RustingStrata.";
                ui.label("Context (-c):").on_hover_text(ctx_tip);
                egui::ComboBox::from_id_salt((id_salt, "ctx"))
                    .selected_text(format!("Preset ({})", spec.ctx_size))
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for c in [8192, 16384, 32768, 65536, 131072, 262144] {
                            ui.selectable_value(&mut spec.ctx_size, c, c.to_string());
                        }
                    });
                ui.add(egui::DragValue::new(&mut spec.ctx_size).range(2048..=1_048_576).speed(1024))
                    .on_hover_text(ctx_tip);

                let kv_tip = "KV Cache Quantization (-ctk / -ctv): Higher (f16/q8_0) = sharper recall + more VRAM; Lower (q4_0/turbo3) = big VRAM savings.";
                ui.label("KV K (-ctk):").on_hover_text(kv_tip);
                egui::ComboBox::from_id_salt((id_salt, "ctk"))
                    .selected_text(&spec.cache_type_k)
                    .width(78.0)
                    .show_ui(ui, |ui| {
                        for k in ["f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "iq4_nl", "turbo4", "turbo3", "turbo2"] {
                            ui.selectable_value(&mut spec.cache_type_k, k.to_string(), k);
                        }
                    });
                ui.label("KV V (-ctv):").on_hover_text(kv_tip);
                egui::ComboBox::from_id_salt((id_salt, "ctv"))
                    .selected_text(&spec.cache_type_v)
                    .width(78.0)
                    .show_ui(ui, |ui| {
                        for v in ["f16", "bf16", "f8_e4m3", "q8_0", "q4_0", "iq4_nl", "turbo4", "turbo3", "turbo2"] {
                            ui.selectable_value(&mut spec.cache_type_v, v.to_string(), v);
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

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut spec.no_kv_offload, "CPU KV (-nkvo)");
                ui.checkbox(&mut spec.kv_unified, "Unified KV (-kvu)");
                ui.checkbox(&mut spec.swa_full, "Full SWA (--swa-full)");
                ui.label("Checkpoints:");
                ui.add(egui::DragValue::new(&mut spec.ctx_checkpoints).range(0..=64));
                ui.label("Cache RAM (MiB):");
                ui.add(egui::DragValue::new(&mut spec.cache_ram_mib).range(-1..=16384).speed(128));
                let par_tip = "Parallel Slots (-np / --parallel): Concurrent request slots. Keep at 1 for single-user full context per slot; higher values split KV cache across slots.";
                ui.label("Parallel (-np):").on_hover_text(par_tip);
                ui.add(egui::DragValue::new(&mut spec.parallel_slots).range(1..=16))
                    .on_hover_text(par_tip);
            });
        });

    // 3. THINKING, SPECULATIVE/MTP & ENGINE THROUGHPUT
    egui::CollapsingHeader::new("3. Thinking, Speculative/MTP & Engine Throughput")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if edit_mode {
                    ui.label("Reasoning Family:");
                    egui::ComboBox::from_id_salt((id_salt, "rfam"))
                        .selected_text(&spec.reasoning_family)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut spec.reasoning_family, "none".to_string(), "none (Instruct)");
                            ui.selectable_value(&mut spec.reasoning_family, "binary".to_string(), "binary (on/off)");
                            ui.selectable_value(&mut spec.reasoning_family, "effort3".to_string(), "effort3 (low/med/xhigh)");
                        });
                }

                match spec.reasoning_family.as_str() {
                    "effort3" => {
                        ui.label("Effort:");
                        egui::ComboBox::from_id_salt((id_salt, "eff3"))
                            .selected_text(&spec.reasoning_mode)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut spec.reasoning_mode, "xhigh".to_string(), "xhigh (Deepest)");
                                ui.selectable_value(&mut spec.reasoning_mode, "medium".to_string(), "medium (Balanced)");
                                ui.selectable_value(&mut spec.reasoning_mode, "low".to_string(), "low (Fast)");
                                ui.selectable_value(&mut spec.reasoning_mode, "off".to_string(), "off (No Thinking)");
                            });
                    }
                    "binary" => {
                        ui.label("Thinking:");
                        egui::ComboBox::from_id_salt((id_salt, "bin"))
                            .selected_text(&spec.reasoning_mode)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut spec.reasoning_mode, "on".to_string(), "on (Step-by-Step Think)");
                                ui.selectable_value(&mut spec.reasoning_mode, "off".to_string(), "off (Instant Direct Reply)");
                            });
                    }
                    _ => {
                        ui.label("Reasoning: Pure Instruct");
                    }
                }

                if spec.reasoning_family != "none" && spec.reasoning_mode != "off" {
                    ui.label("Format:");
                    egui::ComboBox::from_id_salt((id_salt, "rfmt"))
                        .selected_text(&spec.reasoning_format)
                        .width(85.0)
                        .show_ui(ui, |ui| {
                            for rf in ["deepseek", "default", "none"] {
                                ui.selectable_value(&mut spec.reasoning_format, rf.to_string(), rf);
                            }
                        });
                    ui.checkbox(&mut spec.reasoning_preserve, "Preserve Think");
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("Speculative (--spec-type):");
                let mut cur_spec = spec.effective_spec_type().to_string();
                let prev_spec = cur_spec.clone();
                egui::ComboBox::from_id_salt((id_salt, "spectype"))
                    .selected_text(&cur_spec)
                    .width(115.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut cur_spec, "off".to_string(), "off");
                        ui.selectable_value(&mut cur_spec, "draft-mtp".to_string(), "draft-mtp (MTP)");
                        ui.selectable_value(&mut cur_spec, "ngram-simple".to_string(), "ngram-simple");
                        ui.selectable_value(&mut cur_spec, "ngram-mod".to_string(), "ngram-mod");
                    });
                if cur_spec != prev_spec {
                    spec.set_spec_type(&cur_spec);
                }

                if spec.effective_spec_type() != "off" {
                    ui.label("Draft Max:");
                    ui.add(egui::DragValue::new(&mut spec.mtp_draft_max).range(1..=16));
                    ui.label("Min-P:");
                    ui.add(
                        egui::DragValue::new(&mut spec.mtp_draft_p_min)
                            .range(0.0..=0.99)
                            .speed(0.05)
                            .fixed_decimals(2),
                    );
                }
            });

            ui.horizontal_wrapped(|ui| {
                let mut use_mtp_file = spec.is_mtp_draft_enabled();
                let mtp_tip = "Attach an external MTP head or draft model GGUF (--model-draft <path>). Set a dedicated MTP / Draft folder in Edit Mode -> SETUP (blank uses Models Folder). Leave unchecked if MTP weights are built into the main GGUF.";
                if ui
                    .checkbox(
                        &mut use_mtp_file,
                        "Use External MTP / Draft (--model-draft)",
                    )
                    .on_hover_text(mtp_tip)
                    .changed()
                {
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
                    let sel_txt = if spec.mtp_draft_model_rel.trim().is_empty() {
                        "(Select MTP / draft .gguf...)"
                    } else {
                        spec.mtp_draft_model_rel.as_str()
                    };
                    egui::ComboBox::from_id_salt((id_salt, "mtp_draft_combo"))
                        .width(250.0)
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
                    if ui
                        .button("Auto")
                        .on_hover_text("Auto-match the closest MTP / draft .gguf for this model.")
                        .clicked()
                        && let Some(best) =
                            suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mtp, false)
                    {
                        spec.mtp_draft_model_rel = best;
                    }
                    if ui
                        .button("Rescan")
                        .on_hover_text("Rescan MTP / Draft folder for .gguf files.")
                        .clicked()
                    {
                        *scanned_mtp = scan_gguf_models(eff_mtp_dir);
                    }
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
                }
            });

            ui.horizontal_wrapped(|ui| {
                ui.label("Flash Attn (-fa):");
                egui::ComboBox::from_id_salt((id_salt, "fa"))
                    .selected_text(&spec.flash_attn)
                    .width(62.0)
                    .show_ui(ui, |ui| {
                        for f in ["on", "off", "auto"] {
                            ui.selectable_value(&mut spec.flash_attn, f.to_string(), f);
                        }
                    });
                ui.label("Load Mode (-lm):");
                egui::ComboBox::from_id_salt((id_salt, "lm"))
                    .selected_text(&spec.load_mode)
                    .width(68.0)
                    .show_ui(ui, |ui| {
                        for m in ["auto", "none", "mmap", "mlock", "dio"] {
                            ui.selectable_value(&mut spec.load_mode, m.to_string(), m);
                        }
                    });
                ui.label("Batch / uBatch:");
                ui.add(egui::DragValue::new(&mut spec.batch_size).range(128..=8192).speed(128));
                ui.add(egui::DragValue::new(&mut spec.ubatch_size).range(64..=4096).speed(64));
                ui.label("Threads (-t / -tb):");
                ui.add(egui::DragValue::new(&mut spec.threads).range(1..=32));
                ui.add(egui::DragValue::new(&mut spec.threads_batch).range(0..=32));
            });

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut spec.jinja, "--jinja");
                ui.checkbox(&mut spec.enable_metrics, "--metrics");
                ui.label("Verbosity (-lv):");
                ui.add(egui::DragValue::new(&mut spec.verbosity).range(-1..=4));
                ui.label("Timeout (s):");
                ui.add(egui::DragValue::new(&mut spec.server_timeout).range(0..=3600).speed(30));
            });

            ui.horizontal(|ui| {
                ui.label("Extra / Custom Flags:")
                    .on_hover_text("For llama_cpp: appended at the end. For custom engines (e.g. RustingStrata): used verbatim with {model}, {ctx}, {host}, {port}, {addr}.");
                pasteable_singleline(ui, &mut spec.extra_args, 310.0, "Extra CLI flags or full custom engine command...");
                if ui.button("Paste").clicked()
                    && let Some(clip) = runtime::read_from_clipboard() {
                        let cleaned = clip.replace(['\r', '\n'], " ");
                        let trimmed = cleaned.trim();
                        if !trimmed.is_empty() {
                            if !spec.extra_args.trim().is_empty() && !spec.extra_args.ends_with(' ') {
                                spec.extra_args.push(' ');
                            }
                            spec.extra_args.push_str(trimmed);
                        }
                    }
                if !spec.extra_args.is_empty() && ui.button("Clear").clicked() {
                    spec.extra_args.clear();
                }
            });
            plain_help_row(
                ui,
                show_hints,
                pal,
                &[("Speed", c_speed), ("Quality", c_qual)],
                "For custom engines (RustingStrata), put the full flags in Extra / Custom Flags using {model}, {ctx}, and {addr}.",
            );
        });

    // 4. OPTIONAL SAMPLERS & DRY
    egui::CollapsingHeader::new("4. Samplers & DRY (Optional - Open WebUI Overrides When Set)")
        .default_open(false)
        .show(ui, |ui| {
            plain_help_row(
                ui,
                true,
                pal,
                &[("Quality", c_qual)],
                "Temp UP = creative, DOWN = factual. Pres/Rep Pen UP = avoids repetition (keep Pres=0 in Thinking mode). DRY breaks phrase loops in long stories.",
            );
            ui.horizontal_wrapped(|ui| {
                pill_switch(
                    ui,
                    &mut spec.use_custom_sampling,
                    "Samplers: ON",
                    "Samplers: Default",
                    edit_mode,
                    pal,
                    "ON sends explicit sampler flags; OFF lets server/OWU decide.",
                );
                if spec.use_custom_sampling {
                    ui.label("Temp:");
                    ui.add(egui::DragValue::new(&mut spec.temp).speed(0.05).range(0.0..=2.0));
                    ui.label("Min-P:");
                    ui.add(egui::DragValue::new(&mut spec.min_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-P:");
                    ui.add(egui::DragValue::new(&mut spec.top_p).speed(0.01).range(0.0..=1.0));
                    ui.label("Top-K:");
                    ui.add(egui::DragValue::new(&mut spec.top_k).range(0..=200));
                }
            });
            if spec.use_custom_sampling {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Pres Pen:");
                    ui.add(egui::DragValue::new(&mut spec.presence_penalty).speed(0.1).range(0.0..=2.0));
                    ui.label("Rep Pen:");
                    ui.add(egui::DragValue::new(&mut spec.repeat_penalty).speed(0.05).range(0.5..=2.0));
                    ui.label("DRY Mult:");
                    ui.add(egui::DragValue::new(&mut spec.dry_multiplier).speed(0.05).range(0.0..=3.0));
                    ui.label("DRY Base:");
                    ui.add(egui::DragValue::new(&mut spec.dry_base).speed(0.05).range(1.0..=4.0));
                    ui.label("DRY Len:");
                    ui.add(egui::DragValue::new(&mut spec.dry_allowed_length).range(1..=10));
                });
            }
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
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, scanned.clone()));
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
    let (c_vram, c_speed, c_qual, c_ram) = hint_tag_colors(is_light);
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

    // Schema capability & probe banner
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(format!("Engine Schema: {}", schema.display_name))
                .size(11.0)
                .strong()
                .color(pal.accent),
        );
        if !schema.supports_rpc {
            ui.label(
                egui::RichText::new("| LAN RPC: Local Only")
                    .size(10.5)
                    .color(pal.muted),
            )
            .on_hover_text("This engine does not support llama.cpp LAN ggml-rpc; RPC controls are hidden.");
        }
        if !probed_flags.is_empty() {
            ui.label(
                egui::RichText::new(format!("| Probed: {} flags", probed_flags.len()))
                    .size(10.5)
                    .color(ok_col),
            );
        }
    });

    // Version-mismatch warning when switching to a probed build lacking previously saved options
    let unused = schema.unused_options_for_version(&spec.engine_opts, probed_flags);
    if !unused.is_empty() {
        let names: Vec<&str> = unused.iter().map(|o| o.cli_flag).collect();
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

    // One-click presets (e.g., PolyStrata Small-Card Preset / Zero-Swap Speed)
    if !schema.presets.is_empty() {
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Presets:").size(11.0).strong().color(pal.muted));
            for preset in schema.presets {
                let is_reset = preset.reset_others;
                let btn = if is_reset {
                    egui::Button::new(egui::RichText::new(preset.label).size(11.0))
                } else {
                    egui::Button::new(
                        egui::RichText::new(preset.label)
                            .size(11.0)
                            .strong()
                            .color(pal.accent_text),
                    )
                    .fill(pal.accent)
                };
                if ui.add(btn).on_hover_text(preset.tooltip).clicked() {
                    schema.apply_preset(preset.id, &mut spec.engine_opts);
                    *trigger_save_msg = Some(format!("Applied preset '{}'.", preset.label));
                }
            }
        });
    }

    ui.add_space(4.0);

    // Format-aware Model File picker
    let mut model_choices =
        cached_models_for_format(ui, models_dir, schema.model_format, scanned_models, false);
    if edit_mode {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Model ({}):", schema.model_format.label()));
            let prev_model = spec.model_rel_path.clone();
            egui::ComboBox::from_id_salt((id_salt, "schema_model_combo", schema.schema_id))
                .width(305.0)
                .selected_text(&spec.model_rel_path)
                .show_ui(ui, |ui| {
                    for m in &model_choices {
                        ui.selectable_value(&mut spec.model_rel_path, m.clone(), m);
                    }
                });
            if spec.model_rel_path != prev_model {
                *trigger_save_msg = Some(format!("Updated model file to '{}'.", spec.model_rel_path));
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
            if ui.button("Pick...").clicked()
                && let Some(p) = file_dialog_in(models_dir)
                    .add_filter(schema.model_format.label(), schema.model_format.extensions())
                    .pick_file()
            {
                spec.model_rel_path = p
                    .strip_prefix(models_dir)
                    .map(|r| r.to_string_lossy().to_string())
                    .unwrap_or_else(|_| p.to_string_lossy().to_string());
                gguf_cache.remove(&format!("{models_dir}::{}", spec.model_rel_path));
                *trigger_save_msg = Some(format!("Linked model '{}'.", spec.model_rel_path));
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut spec.use_alias, "OWU Alias:")
                .on_hover_text("Sets the model ID exposed in Open WebUI & llama-swap routing.");
            pasteable_singleline(ui, &mut spec.alias, 185.0, "");
            ui.label("Direct Port:");
            ui.add(egui::DragValue::new(port_val).range(1024..=65535))
                .on_hover_text("Local TCP port for direct launch (Routing Sets inject ${PORT} automatically).");
        });
    } else {
        ui.label(egui::RichText::new(format!("Model: {}", spec.model_rel_path)).strong());
    }

    // Core Context & Parallel row (only when supported by schema)
    if !schema.ctx_flag.is_empty() || schema.parallel_flag.is_some() {
        ui.horizontal_wrapped(|ui| {
            if !schema.ctx_flag.is_empty() {
                ui.label(format!("Context ({}):", schema.ctx_flag));
                ui.add(
                    egui::DragValue::new(&mut spec.ctx_size)
                        .range(2048..=1_048_576)
                        .speed(1024),
                );
                for &(lbl, val) in &[
                    ("8k", 8192u32),
                    ("16k", 16384),
                    ("32k", 32768),
                    ("64k", 65536),
                    ("128k", 131072),
                    ("256k", 262144),
                ] {
                    if ui.small_button(lbl).clicked() {
                        spec.ctx_size = val;
                    }
                }
            }
            if let Some(p_flag) = schema.parallel_flag {
                ui.label(format!("Parallel ({p_flag}):"));
                ui.add(egui::DragValue::new(&mut spec.parallel_slots).range(1..=16));
            }
        });
    }

    // Optional mmproj row (when schema supports mmproj_flag)
    if let Some(mm_flag) = schema.mmproj_flag {
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut spec.use_mmproj, format!("Use mmproj ({mm_flag})"))
                .changed()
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
                let sel_txt = if spec.mmproj_rel_path.trim().is_empty() {
                    "(Select mmproj .gguf...)"
                } else {
                    spec.mmproj_rel_path.as_str()
                };
                egui::ComboBox::from_id_salt((id_salt, "schema_mmproj_combo"))
                    .width(250.0)
                    .selected_text(sel_txt)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.mmproj_rel_path, String::new(), "(None)");
                        for m in scanned_mmproj.iter() {
                            ui.selectable_value(&mut spec.mmproj_rel_path, m.clone(), m);
                        }
                    });
                if ui.button("Auto").clicked()
                    && let Some(auto_pick) =
                        suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mmproj, true)
                {
                    spec.mmproj_rel_path = auto_pick;
                }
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
            }
        });
    }

    // Optional Draft / MTP model picker (e.g., PolyStrata --draft-model for DSpark, RustingStrata --mtp-model)
    if let Some(mtp_flag) = schema.mtp_flag {
        ui.horizontal_wrapped(|ui| {
            let mut draft_on = spec.is_mtp_draft_enabled();
            let draft_lbl = if mtp_flag == "--draft-model" {
                format!("Draft Model ({mtp_flag})")
            } else {
                format!("MTP / Draft ({mtp_flag})")
            };
            if ui.checkbox(&mut draft_on, draft_lbl).changed() {
                spec.use_mtp_draft_model = Some(draft_on);
                if draft_on
                    && spec.mtp_draft_model_rel.trim().is_empty()
                    && let Some(auto_pick) =
                        suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mtp, false)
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
                let sel_txt = if spec.mtp_draft_model_rel.trim().is_empty() {
                    "(Select draft/MTP .gguf...)"
                } else {
                    spec.mtp_draft_model_rel.as_str()
                };
                egui::ComboBox::from_id_salt((id_salt, "schema_mtp_combo"))
                    .width(250.0)
                    .selected_text(sel_txt)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut spec.mtp_draft_model_rel, String::new(), "(None)");
                        for m in scanned_mtp.iter() {
                            ui.selectable_value(&mut spec.mtp_draft_model_rel, m.clone(), m);
                        }
                    });
                if ui.button("Auto").clicked()
                    && let Some(auto_pick) =
                        suggest_matching_aux_gguf(&spec.model_rel_path, scanned_mtp, false)
                {
                    spec.mtp_draft_model_rel = auto_pick;
                }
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
            }
        });
    }

    // Dynamic Engine Schema Sections
    for (sidx, sec) in schema.sections.iter().enumerate() {
        let visible_opts: Vec<&EngineOptionSpec> = sec
            .options
            .iter()
            .filter(|o| o.is_visible_for_probed(probed_flags))
            .collect();
        if visible_opts.is_empty() {
            continue;
        }
        ui.add_space(4.0);
        egui::CollapsingHeader::new(sec.title)
            .id_salt((id_salt, schema.schema_id, "sec", sidx))
            .default_open(sec.default_open)
            .show(ui, |ui| {
                for opt in visible_opts {
                    let tag_col = match opt.hint_tag {
                        "[VRAM]" => c_vram,
                        "[Speed]" => c_speed,
                        "[Quality]" => c_qual,
                        _ => c_ram,
                    };
                    ui.horizontal_wrapped(|ui| {
                        let lbl_resp = ui.label(format!("{} ({}):", opt.label, opt.cli_flag));
                        if !opt.tooltip.is_empty() {
                            lbl_resp.on_hover_text(opt.tooltip);
                        }
                        match opt.kind {
                            EngineOptionKind::BoolFlag { default } => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(opt.key)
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
                                    opt.tooltip,
                                );
                                if cur != prev {
                                    if cur == default {
                                        spec.engine_opts.remove(opt.key);
                                    } else {
                                        spec.engine_opts.insert(
                                            opt.key.to_string(),
                                            if cur { "true" } else { "false" }.to_string(),
                                        );
                                    }
                                }
                            }
                            EngineOptionKind::IntRange {
                                min,
                                max,
                                default,
                                ..
                            } => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(opt.key)
                                    .and_then(|s| s.trim().parse::<i32>().ok())
                                    .unwrap_or(default);
                                if ui
                                    .add(egui::DragValue::new(&mut cur).range(min..=max))
                                    .on_hover_text(opt.tooltip)
                                    .changed()
                                {
                                    if cur == default {
                                        spec.engine_opts.remove(opt.key);
                                    } else {
                                        spec.engine_opts
                                            .insert(opt.key.to_string(), cur.to_string());
                                    }
                                }
                            }
                            EngineOptionKind::FloatRange {
                                min,
                                max,
                                step,
                                default,
                                ..
                            } => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(opt.key)
                                    .and_then(|s| s.trim().parse::<f32>().ok())
                                    .unwrap_or(default);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut cur)
                                            .speed(step as f64)
                                            .range(min..=max),
                                    )
                                    .on_hover_text(opt.tooltip)
                                    .changed()
                                {
                                    if (cur - default).abs() < 1e-4 {
                                        spec.engine_opts.remove(opt.key);
                                    } else {
                                        spec.engine_opts
                                            .insert(opt.key.to_string(), format!("{cur:.2}"));
                                    }
                                }
                            }
                            EngineOptionKind::Select { options, default } => {
                                let merged = crate::config::merged_select_options(
                                    schema.schema_id,
                                    opt.key,
                                    options,
                                );
                                let mut cur = spec
                                    .engine_opts
                                    .get(opt.key)
                                    .cloned()
                                    .unwrap_or_else(|| default.to_string());
                                let prev = cur.clone();
                                egui::ComboBox::from_id_salt((
                                    id_salt,
                                    schema.schema_id,
                                    "opt",
                                    opt.key,
                                ))
                                .selected_text(&cur)
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for choice in &merged {
                                        ui.selectable_value(&mut cur, choice.clone(), choice);
                                    }
                                });
                                if cur != prev {
                                    if cur.eq_ignore_ascii_case(default) {
                                        spec.engine_opts.remove(opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.to_string(), cur);
                                    }
                                }
                            }
                            EngineOptionKind::Text {
                                placeholder,
                                default,
                            } => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(opt.key)
                                    .cloned()
                                    .unwrap_or_else(|| default.to_string());
                                if pasteable_singleline(ui, &mut cur, 195.0, placeholder)
                                    .on_hover_text(opt.tooltip)
                                    .changed()
                                {
                                    if cur.trim() == default {
                                        spec.engine_opts.remove(opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.to_string(), cur);
                                    }
                                }
                            }
                        }
                        if show_hints && !opt.hint_tag.is_empty() {
                            ui.label(
                                egui::RichText::new(opt.hint_tag)
                                    .size(10.0)
                                    .strong()
                                    .color(tag_col),
                            );
                        }
                    });
                    if show_hints && !opt.tooltip.is_empty() {
                        ui.label(
                            egui::RichText::new(opt.tooltip)
                                .size(10.0)
                                .color(pal.muted),
                        );
                    }
                }
            });
    }

    let ext_opts = crate::config::extra_options_for_schema(schema.schema_id);
    if !ext_opts.is_empty() {
        ui.add_space(4.0);
        egui::CollapsingHeader::new("External Overrides (engine_overrides.toml)")
            .id_salt((id_salt, schema.schema_id, "ext_overrides"))
            .default_open(true)
            .show(ui, |ui| {
                for opt in &ext_opts {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&opt.label).on_hover_text(&opt.tooltip);
                        match opt.kind.trim().to_ascii_lowercase().as_str() {
                            "bool" => {
                                let def = matches!(
                                    opt.default.trim().to_ascii_lowercase().as_str(),
                                    "1" | "true" | "yes" | "on"
                                );
                                let mut on = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .map(|r| {
                                        matches!(
                                            r.trim().to_ascii_lowercase().as_str(),
                                            "1" | "true" | "yes" | "on"
                                        )
                                    })
                                    .unwrap_or(def);
                                if ui.checkbox(&mut on, "").on_hover_text(&opt.tooltip).changed() {
                                    if on == def {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(
                                            opt.key.clone(),
                                            if on { "true" } else { "false" }.to_string(),
                                        );
                                    }
                                }
                            }
                            "int" => {
                                let def = opt.default.trim().parse::<i64>().unwrap_or(0);
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .and_then(|s| s.trim().parse::<i64>().ok())
                                    .unwrap_or(def);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut cur)
                                            .range((opt.min as i64)..=(opt.max as i64)),
                                    )
                                    .on_hover_text(&opt.tooltip)
                                    .changed()
                                {
                                    if cur == def {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts.insert(opt.key.clone(), cur.to_string());
                                    }
                                }
                            }
                            "float" => {
                                let def = opt.default.trim().parse::<f32>().unwrap_or(0.0);
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .and_then(|s| s.trim().parse::<f32>().ok())
                                    .unwrap_or(def);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut cur)
                                            .speed(opt.step)
                                            .range((opt.min as f32)..=(opt.max as f32)),
                                    )
                                    .on_hover_text(&opt.tooltip)
                                    .changed()
                                {
                                    if (cur - def).abs() < 1e-4 {
                                        spec.engine_opts.remove(&opt.key);
                                    } else {
                                        spec.engine_opts
                                            .insert(opt.key.clone(), format!("{cur:.2}"));
                                    }
                                }
                            }
                            "select" => {
                                let mut cur = spec
                                    .engine_opts
                                    .get(&opt.key)
                                    .cloned()
                                    .unwrap_or_else(|| opt.default.clone());
                                let prev = cur.clone();
                                egui::ComboBox::from_id_salt((
                                    id_salt,
                                    schema.schema_id,
                                    "ext",
                                    &opt.key,
                                ))
                                .selected_text(&cur)
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for choice in &opt.options {
                                        ui.selectable_value(&mut cur, choice.clone(), choice);
                                    }
                                });
                                if cur != prev {
                                    if cur.eq_ignore_ascii_case(&opt.default) {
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
                                if pasteable_singleline(ui, &mut cur, 195.0, &opt.placeholder)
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
                            ui.label(
                                egui::RichText::new(&opt.hint_tag)
                                    .size(10.0)
                                    .strong()
                                    .color(pal.muted),
                            );
                        }
                    });
                    if show_hints && !opt.tooltip.is_empty() {
                        ui.label(
                            egui::RichText::new(&opt.tooltip)
                                .size(10.0)
                                .color(pal.muted),
                        );
                    }
                }
            });
    }

    // Extra / Custom Flags passthrough
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("Extra Flags:")
            .on_hover_text("Optional extra CLI flags appended verbatim to the generated engine command.");
        pasteable_singleline(ui, &mut spec.extra_args, 330.0, "--any-extra-flag value");
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("Edit engine_overrides.toml")
            .on_hover_text(format!(
                "Open {} to add new dropdown values or custom flags without recompiling.",
                crate::config::default_overrides_path().display()
            ))
            .clicked()
        {
            crate::config::open_overrides_file_in_editor();
        }
        if ui
            .small_button("Reload Overrides")
            .on_hover_text("Re-read engine_overrides.toml immediately (no restart needed).")
            .clicked()
        {
            crate::config::reload_default_engine_overrides();
        }
        let ov_status = crate::config::last_overrides_status();
        if !ov_status.is_empty() {
            ui.label(egui::RichText::new(ov_status).size(10.5).color(pal.muted));
        }
    });
}

#[allow(clippy::too_many_arguments)]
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
            ui.checkbox(&mut prof.single.use_alias, "OWU Alias:");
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