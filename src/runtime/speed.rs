//! MODULE: src/runtime/speed.rs
//! OWNS: Live prompt-processing (`PP`) and token-generation (`TG`) speed parsing and turn locking.
//! DEPENDS_ON: std
//! INVARIANTS: Locks last completed turn's PP/TG values until a new generation starts or backend unloads.
//! TESTS: tests/runtime_telemetry_tests.rs

/// Snapshot of live or last-turn inference speeds in tokens/second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeedMetrics {
    pub pp_tps: Option<f64>,
    pub tg_tps: Option<f64>,
    pub active: bool,
}

impl SpeedMetrics {
    pub fn has_any(&self) -> bool {
        self.pp_tps.is_some() || self.tg_tps.is_some()
    }
}

/// Stateful speed tracker updated incrementally from backend console lines and `/slots` polls.
#[derive(Debug, Clone, Default)]
pub struct SpeedTracker {
    pub metrics: SpeedMetrics,
}

impl SpeedTracker {
    pub fn reset(&mut self) {
        self.metrics = SpeedMetrics::default();
    }

    pub fn ingest_line(&mut self, line: &str) -> bool {
        let (pp, tg) = parse_speed_from_line(line);
        let mut changed = false;
        if let Some(v) = pp
            && v > 0.0
        {
            self.metrics.pp_tps = Some(v);
            changed = true;
        }
        if let Some(v) = tg
            && v > 0.0
        {
            self.metrics.tg_tps = Some(v);
            changed = true;
        }
        changed
    }

    pub fn update_from_slots(&mut self, pp: Option<f64>, tg: Option<f64>, is_processing: bool) {
        self.metrics.active = is_processing;
        if let Some(v) = pp
            && v > 0.0
        {
            self.metrics.pp_tps = Some(v);
        }
        if let Some(v) = tg
            && v > 0.0
        {
            self.metrics.tg_tps = Some(v);
        }
    }
}

/// Extracts `(pp_tps, tg_tps)` from a single backend log line across llama.cpp, ik_llama,
/// RustingStrata, PolyStrata, and Strata output formats.
pub fn parse_speed_from_line(line: &str) -> (Option<f64>, Option<f64>) {
    let lower = line.to_ascii_lowercase();

    // 1. llama.cpp / ik_llama timing lines:
    //    "prompt eval time = 123.45 ms / 512 tokens ( 0.24 ms per token, 4147.43 tokens per second)"
    //    "eval time = 987.65 ms / 64 tokens ( 15.43 ms per token, 64.80 tokens per second)"
    if lower.contains("tokens per second") || lower.contains("tok/s") {
        if lower.contains("prompt eval time") {
            let v = extract_number_before(&lower, "tokens per second")
                .or_else(|| extract_number_before(&lower, "tok/s"));
            return (v, None);
        }
        if lower.contains("eval time") && !lower.contains("prompt eval") {
            let v = extract_number_before(&lower, "tokens per second")
                .or_else(|| extract_number_before(&lower, "tok/s"));
            return (None, v);
        }
    }

    // 2. Combined or standalone "pp: 335.3 tok/s" / "tg: 63.9 tok/s" / "prefill ... tok/s" / "decode ... tok/s"
    let mut pp = None;
    let mut tg = None;

    for marker in ["pp:", "pp=", "prefill:", "prefill=", "prompt:"] {
        if let Some(pos) = lower.find(marker)
            && let Some(v) = extract_first_number(&lower[pos + marker.len()..])
            && lower[pos..].contains("tok/s")
        {
            pp = Some(v);
            break;
        }
    }
    for marker in ["tg:", "tg=", "decode:", "decode=", "gen:"] {
        if let Some(pos) = lower.find(marker)
            && let Some(v) = extract_first_number(&lower[pos + marker.len()..])
            && lower[pos..].contains("tok/s")
        {
            tg = Some(v);
            break;
        }
    }

    if pp.is_none() && tg.is_none() && lower.contains("tok/s") {
        if lower.contains("prefill") || lower.contains("prompt") {
            pp = extract_number_before(&lower, "tok/s");
        } else if lower.contains("decode") || lower.contains("generated") || lower.contains("eval") {
            tg = extract_number_before(&lower, "tok/s");
        }
    }

    (pp, tg)
}

fn extract_number_before(haystack: &str, needle: &str) -> Option<f64> {
    let idx = haystack.find(needle)?;
    let before = haystack[..idx].trim_end();
    let token = before
        .rsplit(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find(|t| !t.is_empty())?;
    token.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

fn extract_first_number(slice: &str) -> Option<f64> {
    let start = slice.find(|c: char| c.is_ascii_digit())?;
    let rest = &slice[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    rest[..end]
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}