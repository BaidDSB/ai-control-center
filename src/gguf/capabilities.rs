//! MODULE: src/gguf/capabilities.rs
//! OWNS: Deriving `ModelCapabilities` from GGUF metadata and evaluating schema `CapReq` predicates.
//! DEPENDS_ON: gguf::reader::GgufInfo, schema::CapReq
//! INVARIANTS: `ModelCapabilities::unknown()` must pass every `CapReq` so non-GGUF engines never hide options.
//! TESTS: tests/schema_gguf_tests.rs

use super::reader::GgufInfo;
use crate::schema::CapReq;

/// Reasoning style detected from `tokenizer.chat_template`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReasoningKind {
    None,
    Binary,
    EffortDiscrete(Vec<String>),
    EffortNumeric,
}

/// Capabilities probed from a GGUF header (or `unknown()` for non-GGUF formats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCapabilities {
    pub known: bool,
    pub is_moe: bool,
    pub has_baked_mtp: bool,
    pub has_swa: bool,
    pub is_recurrent: bool,
    pub reasoning: ReasoningKind,
}

impl ModelCapabilities {
    /// Safe fallback for non-GGUF models or unprobed paths: hides nothing.
    pub fn unknown() -> Self {
        Self {
            known: false,
            is_moe: true,
            has_baked_mtp: true,
            has_swa: true,
            is_recurrent: true,
            reasoning: ReasoningKind::EffortDiscrete(vec![
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string(),
            ]),
        }
    }

    /// Evaluates whether a schema option's `CapReq` is satisfied by this model.
    pub fn supports(&self, req: CapReq) -> bool {
        if !self.known {
            return true;
        }
        match req {
            CapReq::Moe => self.is_moe,
            CapReq::Reasoning => self.reasoning != ReasoningKind::None,
            CapReq::BinaryReasoning => matches!(self.reasoning, ReasoningKind::Binary),
            CapReq::EffortReasoning => matches!(self.reasoning, ReasoningKind::EffortDiscrete(_)),
            CapReq::NumericReasoning => matches!(self.reasoning, ReasoningKind::EffortNumeric),
            CapReq::Swa => self.has_swa,
            CapReq::Recurrent => self.is_recurrent,
            CapReq::BakedMtp => self.has_baked_mtp,
        }
    }

    /// Returns narrowed effort choices when discrete effort levels were detected, plus `"off"`.
    pub fn narrowed_effort_choices(&self) -> Option<Vec<String>> {
        if !self.known {
            return None;
        }
        if let ReasoningKind::EffortDiscrete(levels) = &self.reasoning
            && !levels.is_empty()
        {
            let mut out = vec!["default".to_string(), "off".to_string()];
            for lvl in levels {
                if !out.iter().any(|x| x.eq_ignore_ascii_case(lvl)) {
                    out.push(lvl.clone());
                }
            }
            return Some(out);
        }
        None
    }
}

/// Inspects a parsed `GgufInfo` header to derive structured `ModelCapabilities`.
pub fn detect_capabilities(info: &GgufInfo) -> ModelCapabilities {
    let arch = info.arch.to_ascii_lowercase();
    let is_recurrent = info.has_ssm_metadata
        || matches!(
            arch.as_str(),
            "mamba" | "mamba2" | "rwkv" | "rwkv6" | "rwkv7" | "qwen35" | "qwen35moe" | "qwen3next"
        );

    let reasoning = detect_reasoning_kind(&info.chat_template);

    ModelCapabilities {
        known: true,
        is_moe: info.expert_count > 0,
        has_baked_mtp: info.nextn_predict_layers > 0,
        has_swa: info.sliding_window > 0,
        is_recurrent,
        reasoning,
    }
}

fn detect_reasoning_kind(tpl: &str) -> ReasoningKind {
    if tpl.trim().is_empty() {
        return ReasoningKind::None;
    }
    let lower = tpl.to_ascii_lowercase();

    if lower.contains("reasoning_effort") {
        let mut levels = Vec::new();
        for candidate in ["minimal", "low", "medium", "high", "xhigh"] {
            let single = format!("'{candidate}'");
            let double = format!("\"{candidate}\"");
            if lower.contains(&single) || lower.contains(&double) {
                levels.push(candidate.to_string());
            }
        }
        if !levels.is_empty() {
            return ReasoningKind::EffortDiscrete(levels);
        }
        if lower.contains("| float") || lower.contains("<= 0.") || lower.contains(">= 0.") {
            return ReasoningKind::EffortNumeric;
        }
        return ReasoningKind::EffortDiscrete(vec![
            "low".to_string(),
            "medium".to_string(),
            "high".to_string(),
        ]);
    }

    if lower.contains("enable_thinking") || lower.contains("<think>") {
        return ReasoningKind::Binary;
    }

    ReasoningKind::None
}