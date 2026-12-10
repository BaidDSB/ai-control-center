use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ReasoningKind {
    /// Non-GGUF format, unreadable header, or GGUF without a chat template.
    #[default]
    Unknown,
    /// Valid chat template present with no thinking/reasoning tokens.
    None,
    /// Boolean thinking toggle (e.g. `enable_thinking`) or built-in `<think>` tags.
    Binary,
    /// Discrete `reasoning_effort` levels detected from the chat template.
    EffortDiscrete(Vec<String>),
    /// Numeric float `reasoning_effort` (e.g. `0.0..=1.0`).
    EffortNumeric,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelCapabilities {
    pub probed: bool,
    pub reasoning: ReasoningKind,
    pub is_moe: bool,
    pub has_baked_mtp: bool,
    pub has_swa: bool,
    pub is_recurrent: bool,
}

impl ModelCapabilities {
    pub fn unknown() -> Self {
        Self::default()
    }

    /// True only when a valid GGUF chat template was inspected and confirmed pure-instruct.
    pub fn reasoning_is_absent(&self) -> bool {
        self.probed && self.reasoning == ReasoningKind::None
    }

    /// True when the model explicitly advertises thinking/reasoning support.
    pub fn has_reasoning(&self) -> bool {
        !matches!(self.reasoning, ReasoningKind::None | ReasoningKind::Unknown)
    }
}

#[derive(Clone, Debug, Default)]
pub struct GgufInfo {
    pub valid: bool,
    pub file_size_gb: f64,
    pub arch: String,
    pub block_count: Option<u64>,
    pub context_length: Option<u64>,
    pub expert_count: Option<u64>,
    pub head_count: Option<u64>,
    pub head_count_kv: Option<u64>,
    pub embedding_length: Option<u64>,
    pub key_length: Option<u64>,
    pub value_length: Option<u64>,
    pub capabilities: ModelCapabilities,
}

#[derive(Clone, Debug, Default)]
pub struct VramEstimate {
    pub weights_vram_gb: f64,
    pub kv_cache_gb: f64,
    pub overhead_gb: f64,
    pub total_vram_gb: f64,
    pub total_ram_offload_gb: f64,
    pub is_approximate: bool,
}

fn kv_bytes_per_elem(kind: &str) -> f64 {
    match kind.trim().to_ascii_lowercase().as_str() {
        "f32" => 4.0,
        "f16" | "bf16" => 2.0,
        "q8_0" => 1.0625,
        "q5_0" | "q5_1" => 0.6875,
        "q4_0" | "q4_1" | "iq4_nl" | "turbo4" | "tq4" => 0.5625,
        "turbo3" | "tq3" => 0.4375,
        "turbo2" | "tq2" => 0.3125,
        _ => 1.0625,
    }
}

pub fn estimate_profile_vram(info: &GgufInfo, spec: &super::schema::ModelSpec) -> Option<VramEstimate> {
    if !info.valid || info.file_size_gb <= 0.0 {
        return None;
    }
    let layers = info.block_count.unwrap_or(32).max(1) as f64;
    let gpu_layer_frac = if spec.ngl_mode == "auto" {
        1.0
    } else {
        (spec.ngl_layers as f64 / layers).clamp(0.0, 1.0)
    };

    let mut weights_vram = info.file_size_gb * gpu_layer_frac;
    let mut ram_offload = (info.file_size_gb - weights_vram).max(0.0);

    let is_moe = info.expert_count.unwrap_or(0) > 1 || spec.moe_enabled;
    if is_moe {
        if spec.all_moe_cpu {
            let moved = weights_vram * 0.84;
            weights_vram -= moved;
            ram_offload += moved;
        } else if spec.moe_enabled && spec.n_cpu_moe > 0 {
            let off_frac = (spec.n_cpu_moe as f64 / layers).clamp(0.0, 1.0);
            let moved = weights_vram * 0.84 * off_frac;
            weights_vram -= moved;
            ram_offload += moved;
            if spec.moe_cache_mib > 0 {
                let cache_gb = spec.moe_cache_mib as f64 / 1024.0;
                weights_vram += cache_gb;
                ram_offload = (ram_offload - cache_gb).max(0.0);
            }
        }
    } else if spec.n_cpu_ffn > 0 {
        let off_frac = (spec.n_cpu_ffn as f64 / layers).clamp(0.0, 1.0);
        let moved = weights_vram * 0.65 * off_frac;
        weights_vram -= moved;
        ram_offload += moved;
    }

    let b_k = kv_bytes_per_elem(&spec.cache_type_k);
    let b_v = kv_bytes_per_elem(&spec.cache_type_v);
    let ctx = spec.ctx_size.max(512) as f64;
    let parallel = spec.parallel_slots.max(1) as f64;

    let (kv_total_gb, is_approximate) = if let Some(h_kv) = info.head_count_kv {
        let fallback_dim = match (info.embedding_length, info.head_count) {
            (Some(emb), Some(hc)) if hc > 0 => emb / hc,
            _ => 128,
        };
        let d_k = info.key_length.unwrap_or(fallback_dim) as f64;
        let d_v = info.value_length.unwrap_or(fallback_dim) as f64;
        let bytes = layers * ctx * parallel * (h_kv as f64) * (d_k * b_k + d_v * b_v);
        (bytes / (1024.0 * 1024.0 * 1024.0), false)
    } else {
        let approx_gb = 0.000125 * layers * (ctx / 1024.0) * parallel * ((b_k + b_v) * 0.5);
        (approx_gb, true)
    };

    let kv_vram_gb = if spec.no_kv_offload || gpu_layer_frac <= 0.0 {
        ram_offload += kv_total_gb;
        0.0
    } else {
        kv_total_gb
    };

    let overhead_gb = if gpu_layer_frac > 0.0 { 0.45 } else { 0.0 };
    let total_vram_gb = weights_vram + kv_vram_gb + overhead_gb;

    Some(VramEstimate {
        weights_vram_gb: weights_vram,
        kv_cache_gb: kv_vram_gb,
        overhead_gb,
        total_vram_gb,
        total_ram_offload_gb: ram_offload,
        is_approximate: is_approximate || spec.ngl_mode == "auto",
    })
}

fn read_u32_le<R: Read>(r: &mut R) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_u64_le<R: Read>(r: &mut R) -> Option<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

const MAX_GGUF_SKIP_STR_BYTES: u64 = 64 * 1024 * 1024;
const MAX_GGUF_CHAT_TEMPLATE_BYTES: usize = 262_144;
const MAX_GGUF_ARRAY_ELEMS: u64 = 1_000_000;

fn read_gguf_str<R: Read>(r: &mut R) -> Option<String> {
    let len = usize::try_from(read_u64_le(r)?).ok()?;
    if len > 4096 {
        return None;
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn read_gguf_str_lossy<R: Read + Seek>(r: &mut R, max_len: usize) -> Option<Option<String>> {
    let len = read_u64_le(r)?;
    if len > max_len as u64 {
        if len > MAX_GGUF_SKIP_STR_BYTES {
            return None;
        }
        r.seek(SeekFrom::Current(i64::try_from(len).ok()?)).ok()?;
        return Some(None);
    }
    let len_usize = usize::try_from(len).ok()?;
    let mut buf = vec![0u8; len_usize];
    r.read_exact(&mut buf).ok()?;
    Some(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn gguf_fixed_elem_size(vtype: u32) -> Option<u64> {
    match vtype {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn read_gguf_uint<R: Read>(r: &mut R, vtype: u32) -> Option<u64> {
    match vtype {
        4 => read_u32_le(r).map(|v| v as u64),
        10 => read_u64_le(r),
        _ => None,
    }
}

fn skip_gguf_val<R: Read + Seek>(r: &mut R, vtype: u32) -> Option<()> {
    if let Some(sz) = gguf_fixed_elem_size(vtype) {
        r.seek(SeekFrom::Current(sz as i64)).ok()?;
        return Some(());
    }
    match vtype {
        8 => {
            let len = read_u64_le(r)?;
            if len > MAX_GGUF_SKIP_STR_BYTES {
                return None;
            }
            r.seek(SeekFrom::Current(i64::try_from(len).ok()?)).ok()?;
        }
        9 => {
            let elem_type = read_u32_le(r)?;
            let count = read_u64_le(r)?;
            if count > MAX_GGUF_ARRAY_ELEMS {
                return None;
            }
            if let Some(sz) = gguf_fixed_elem_size(elem_type) {
                let total = count.checked_mul(sz)?;
                r.seek(SeekFrom::Current(i64::try_from(total).ok()?)).ok()?;
            } else {
                for _ in 0..count {
                    skip_gguf_val(r, elem_type)?;
                }
            }
        }
        _ => return None,
    }
    Some(())
}

/// Classifies thinking/reasoning support from a GGUF `tokenizer.chat_template` string.
pub fn classify_chat_template(template: &str) -> ReasoningKind {
    let trimmed = template.trim();
    if trimmed.is_empty() {
        return ReasoningKind::Unknown;
    }
    let low = trimmed.to_ascii_lowercase();

    let has_effort_var = low.contains("reasoning_effort");
    if has_effort_var
        && (low.contains("reasoning_effort | float")
            || low.contains("reasoning_effort|float")
            || low.contains("float(reasoning_effort)")
            || low.contains("reasoning_effort > 0")
            || low.contains("reasoning_effort >= 0")
            || low.contains("reasoning_effort > 0."))
    {
        return ReasoningKind::EffortNumeric;
    }

    if has_effort_var {
        const KNOWN_LEVELS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];
        let mut levels: Vec<String> = Vec::new();
        for &lvl in KNOWN_LEVELS {
            let sq = format!("'{lvl}'");
            let dq = format!("\"{lvl}\"");
            if low.contains(&sq) || low.contains(&dq) {
                levels.push(lvl.to_string());
            }
        }
        if levels.len() >= 2 {
            return ReasoningKind::EffortDiscrete(levels);
        }
        let fallback = if low.contains("xhigh") {
            vec!["low".to_string(), "medium".to_string(), "xhigh".to_string()]
        } else {
            vec!["low".to_string(), "medium".to_string(), "high".to_string()]
        };
        return ReasoningKind::EffortDiscrete(fallback);
    }

    if low.contains("enable_thinking")
        || low.contains("enable_reasoning")
        || low.contains("include_reasoning")
        || low.contains("thinking_mode")
        || low.contains("<think>")
        || low.contains("</think>")
        || low.contains("<|thought|>")
        || low.contains("<|channel>thought")
        || low.contains("[think]")
    {
        return ReasoningKind::Binary;
    }

    ReasoningKind::None
}

pub fn probe_gguf_header(models_dir: &str, rel_path: &str) -> GgufInfo {
    let full = Path::new(models_dir).join(rel_path);
    let Ok(meta) = fs::metadata(&full) else { return GgufInfo::default(); };
    let size_gb = meta.len() as f64 / (1024.0 * 1024.0 * 1024.0);
    let Ok(file) = File::open(&full) else { return GgufInfo::default(); };
    let mut r = BufReader::with_capacity(64 * 1024, file);
    let mut magic = [0u8; 4];
    if r.read_exact(&mut magic).is_err() || &magic != b"GGUF" { return GgufInfo::default(); }
    let Some(ver) = read_u32_le(&mut r) else { return GgufInfo::default(); };
    if !(2..=3).contains(&ver) { return GgufInfo::default(); }
    let Some(_t) = read_u64_le(&mut r) else { return GgufInfo::default(); };
    let Some(kv_cnt) = read_u64_le(&mut r) else { return GgufInfo::default(); };

    let mut info = GgufInfo {
        valid: true,
        file_size_gb: size_gb,
        arch: "unknown".to_string(),
        capabilities: ModelCapabilities {
            probed: true,
            ..ModelCapabilities::default()
        },
        ..GgufInfo::default()
    };

    for _ in 0..kv_cnt.min(1024) {
        let Some(key) = read_gguf_str(&mut r) else { break; };
        let Some(vtype) = read_u32_le(&mut r) else { break; };
        let is_uint = vtype == 4 || vtype == 10;

        if key.contains(".ssm.") || key.contains(".wkv.") || key.contains(".shortconv.") {
            info.capabilities.is_recurrent = true;
        }

        if key == "general.architecture" && vtype == 8 {
            if let Some(s) = read_gguf_str(&mut r) {
                info.arch = s;
            } else {
                break;
            }
        } else if key == "tokenizer.chat_template" && vtype == 8 {
            match read_gguf_str_lossy(&mut r, MAX_GGUF_CHAT_TEMPLATE_BYTES) {
                Some(Some(tpl)) => info.capabilities.reasoning = classify_chat_template(&tpl),
                Some(None) => {}
                None => break,
            }
        } else if key.ends_with(".block_count") && is_uint {
            info.block_count = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".context_length") && is_uint {
            info.context_length = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".expert_count") && is_uint {
            info.expert_count = read_gguf_uint(&mut r, vtype);
            if info.expert_count.unwrap_or(0) > 1 {
                info.capabilities.is_moe = true;
            }
        } else if key.ends_with(".nextn_predict_layers") && is_uint {
            if read_gguf_uint(&mut r, vtype).unwrap_or(0) > 0 {
                info.capabilities.has_baked_mtp = true;
            }
        } else if (key.ends_with(".sliding_window") || key.ends_with(".attention.sliding_window"))
            && is_uint
        {
            if read_gguf_uint(&mut r, vtype).unwrap_or(0) > 0 {
                info.capabilities.has_swa = true;
            }
        } else if key.ends_with(".embedding_length") && is_uint {
            info.embedding_length = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".attention.head_count") && is_uint {
            info.head_count = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".attention.head_count_kv") && is_uint {
            info.head_count_kv = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".attention.key_length") && is_uint {
            info.key_length = read_gguf_uint(&mut r, vtype);
        } else if key.ends_with(".attention.value_length") && is_uint {
            info.value_length = read_gguf_uint(&mut r, vtype);
        } else if skip_gguf_val(&mut r, vtype).is_none() {
            break;
        }
    }
    info
}

pub fn scan_models_for_extensions(root: &str, exts: &[&str]) -> Vec<String> {
    let base = Path::new(root);
    let mut found = Vec::new();
    if !base.exists() || exts.is_empty() {
        return found;
    }
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(ext) = p.extension()
                    && exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted))
                    && let Ok(rel) = p.strip_prefix(base)
                {
                    found.push(rel.to_string_lossy().to_string());
                }
            }
        }
    }
    found.sort();
    found
}

pub fn scan_gguf_models(root: &str) -> Vec<String> {
    scan_models_for_extensions(root, &["gguf"])
}

fn aux_match_tokens(path_str: &str) -> Vec<String> {
    let fname = path_str
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path_str)
        .to_ascii_lowercase();
    let stem = fname.strip_suffix(".gguf").unwrap_or(&fname);
    let stop: &[&str] = &[
        "gguf", "mmproj", "vision", "proj", "projector", "mtp", "draft", "head",
        "instruct", "chat", "base", "it", "ud", "bf16", "f16", "f32", "fp16",
        "q8", "q6", "q5", "q4", "q3", "q2", "iq4", "iq3", "iq2", "iq1",
        "k", "xl", "l", "m", "s", "xs", "xxs", "nl", "0", "1", "model",
    ];
    let mut toks = Vec::new();
    let mut cur = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' {
            cur.push(ch);
        } else if !cur.is_empty() {
            let t = cur.trim_matches('.').to_string();
            if t.len() >= 2 && !stop.contains(&t.as_str()) && !toks.contains(&t) {
                toks.push(t);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let t = cur.trim_matches('.').to_string();
        if t.len() >= 2 && !stop.contains(&t.as_str()) && !toks.contains(&t) {
            toks.push(t);
        }
    }
    toks
}

/// Suggests the best-matching mmproj or MTP/draft GGUF from `candidates` for a given main GGUF.
pub fn suggest_matching_aux_gguf(
    model_rel_path: &str,
    candidates: &[String],
    prefer_mmproj: bool,
) -> Option<String> {
    let main_toks = aux_match_tokens(model_rel_path);
    if main_toks.is_empty() || candidates.is_empty() {
        return None;
    }
    let main_fname = model_rel_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(model_rel_path);

    let mut best: Option<(i32, &String)> = None;
    for cand in candidates {
        let cand_fname = cand.rsplit(['\\', '/']).next().unwrap_or(cand);
        if cand_fname.eq_ignore_ascii_case(main_fname) {
            continue;
        }
        let low = cand_fname.to_ascii_lowercase();
        let cand_toks = aux_match_tokens(cand);

        let mut shared = 0i32;
        for mt in &main_toks {
            if cand_toks.iter().any(|ct| ct == mt) {
                shared += if mt.ends_with('b') && mt[..mt.len() - 1].chars().all(|c| c.is_ascii_digit() || c == '.') {
                    5
                } else {
                    4
                };
            } else if mt.len() >= 4
                && cand_toks
                    .iter()
                    .any(|ct| ct.len() >= 4 && (ct.starts_with(mt.as_str()) || mt.starts_with(ct.as_str())))
            {
                shared += 2;
            }
        }
        if shared == 0 {
            continue;
        }

        let is_mm = low.contains("mmproj") || low.contains("vision") || low.contains("projector");
        let is_mtp = low.contains("mtp") || low.contains("draft");
        let mut score = shared;
        if prefer_mmproj {
            if is_mm {
                score += 6;
            }
            if is_mtp {
                score -= 6;
            }
        } else {
            if is_mtp {
                score += 6;
            }
            if is_mm {
                score -= 6;
            }
        }

        if score > 0 && best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, cand));
        }
    }
    best.map(|(_, s)| s.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn push_kv_str(buf: &mut Vec<u8>, k: &str, v: &str) {
        push_str(buf, k);
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(buf, v);
    }

    fn push_kv_u32(buf: &mut Vec<u8>, k: &str, v: u32) {
        push_str(buf, k);
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&v.to_le_bytes());
    }

    fn build_gguf(kv_count: u64, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&kv_count.to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn classify_chat_template_detects_all_reasoning_kinds() {
        assert_eq!(classify_chat_template(""), ReasoningKind::Unknown);
        assert_eq!(
            classify_chat_template("{% for m in messages %}{{ m.role }}: {{ m.content }}{% endfor %}"),
            ReasoningKind::None
        );
        assert_eq!(
            classify_chat_template("{% if enable_thinking %}<think>\n{% endif %}"),
            ReasoningKind::Binary
        );
        assert_eq!(
            classify_chat_template("{% if true %}<|channel>thought\n{% endif %}"),
            ReasoningKind::Binary
        );
        assert_eq!(
            classify_chat_template(
                "{% if reasoning_effort == 'low' %}L{% elif reasoning_effort == 'medium' %}M{% elif reasoning_effort == 'xhigh' %}X{% endif %}"
            ),
            ReasoningKind::EffortDiscrete(vec![
                "low".to_string(),
                "medium".to_string(),
                "xhigh".to_string(),
            ])
        );
        assert_eq!(
            classify_chat_template(
                "{% if reasoning_effort in [\"low\", \"medium\", \"high\"] %}{{ reasoning_effort }}{% endif %}"
            ),
            ReasoningKind::EffortDiscrete(vec![
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
            ])
        );
        assert_eq!(
            classify_chat_template("{% if reasoning_effort | float > 0.0 %}<think>{% endif %}"),
            ReasoningKind::EffortNumeric
        );
    }

    #[test]
    fn probe_gguf_header_detects_moe_mtp_swa_ssm_and_large_template_after_arrays() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "acc_gguf_caps_{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&tmp_dir);
        let dir_str = tmp_dir.to_string_lossy().to_string();

        // 1. Rich hybrid MoE + MTP + SWA + SSM model with fixed/string arrays before a >5 KiB template
        let mut body = Vec::new();
        push_kv_str(&mut body, "general.architecture", "qwen35moe");
        push_kv_u32(&mut body, "qwen35moe.block_count", 64);
        push_kv_u32(&mut body, "qwen35moe.expert_count", 128);
        push_kv_u32(&mut body, "qwen35moe.nextn_predict_layers", 1);
        push_kv_u32(&mut body, "qwen35moe.attention.sliding_window", 4096);
        push_kv_u32(&mut body, "qwen35moe.ssm.state_size", 128);

        // Fixed-size u32 array (fast seek path)
        push_str(&mut body, "tokenizer.ggml.token_type");
        body.extend_from_slice(&9u32.to_le_bytes()); // ARRAY
        body.extend_from_slice(&4u32.to_le_bytes()); // UINT32
        body.extend_from_slice(&512u64.to_le_bytes());
        for _ in 0..512 {
            body.extend_from_slice(&1u32.to_le_bytes());
        }

        // String array (vocab skip path)
        push_str(&mut body, "tokenizer.ggml.tokens");
        body.extend_from_slice(&9u32.to_le_bytes()); // ARRAY
        body.extend_from_slice(&8u32.to_le_bytes()); // STRING
        body.extend_from_slice(&8u64.to_le_bytes());
        for i in 0..8 {
            push_str(&mut body, &format!("tok_{i}"));
        }

        // > 5 KiB chat template (tests > 4096 cap)
        let pad = " ".repeat(5200);
        let tpl = format!(
            "{pad}{{% if reasoning_effort == 'low' %}}low{{% elif reasoning_effort == 'medium' %}}med{{% elif reasoning_effort == 'xhigh' %}}xh{{% endif %}}"
        );
        push_kv_str(&mut body, "tokenizer.chat_template", &tpl);

        fs::write(tmp_dir.join("hybrid.gguf"), build_gguf(9, &body)).expect("write hybrid");
        let hybrid = probe_gguf_header(&dir_str, "hybrid.gguf");
        assert!(hybrid.valid);
        assert!(hybrid.capabilities.probed);
        assert!(hybrid.capabilities.is_moe);
        assert!(hybrid.capabilities.has_baked_mtp);
        assert!(hybrid.capabilities.has_swa);
        assert!(hybrid.capabilities.is_recurrent);
        assert!(hybrid.capabilities.has_reasoning());
        assert_eq!(
            hybrid.capabilities.reasoning,
            ReasoningKind::EffortDiscrete(vec![
                "low".to_string(),
                "medium".to_string(),
                "xhigh".to_string(),
            ])
        );

        // 2. Dense pure-instruct model
        let mut dense_body = Vec::new();
        push_kv_str(&mut dense_body, "general.architecture", "mistral");
        push_kv_u32(&mut dense_body, "mistral.block_count", 40);
        push_kv_str(
            &mut dense_body,
            "tokenizer.chat_template",
            "{% for m in messages %}[INST] {{ m.content }} [/INST]{% endfor %}",
        );
        fs::write(tmp_dir.join("dense.gguf"), build_gguf(3, &dense_body)).expect("write dense");
        let dense = probe_gguf_header(&dir_str, "dense.gguf");
        assert!(dense.valid);
        assert!(dense.capabilities.probed);
        assert!(!dense.capabilities.is_moe);
        assert!(!dense.capabilities.has_baked_mtp);
        assert!(!dense.capabilities.has_swa);
        assert!(!dense.capabilities.is_recurrent);
        assert!(dense.capabilities.reasoning_is_absent());
        assert!(!dense.capabilities.has_reasoning());

        // 3. Non-GGUF format (.basalt / .json) falls back to unknown()
        fs::write(tmp_dir.join("model.basalt"), b"{\"format\":\"basalt\"}").expect("write basalt");
        let non_gguf = probe_gguf_header(&dir_str, "model.basalt");
        assert!(!non_gguf.valid);
        assert_eq!(non_gguf.capabilities, ModelCapabilities::unknown());
        assert!(!non_gguf.capabilities.reasoning_is_absent());

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}