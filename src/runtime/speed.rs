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
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return false;
        }
        let low = trimmed.to_ascii_lowercase();
        if is_ignored_control_line(&low) {
            return false;
        }

        let prev = self.metrics;

        // Start-of-turn cues (clear previous turn's TG when a new prefill begins)
        let is_strata_prompt = low.contains("reading the prompt:") || low.contains("reading prompt:");
        if low.contains("slot launch_slot_:") || low.contains("slot is processing task")
            || low.contains("new prompt, n_ctx_slot")
            || low.contains("prompt processing progress")
            || (low.contains("prefilling") && !contains_speed_unit(&low))
            || (is_strata_prompt && self.metrics.tg_tps.is_some())
        {
            self.metrics.active = true;
            self.metrics.tg_tps = None;
        }

        // End-of-turn cues (keep last PP/TG locked)
        if low.contains("slot release:") || low.contains("slot released")
            || low.contains("all slots are idle")
            || low.contains("request completed")
            || ((low.contains("/v1/chat/completions") || low.contains("/v1/completions"))
                && low.contains(" 200 "))
        {
            self.metrics.active = false;
        }

        let (pp, tg) = parse_speed_from_line(trimmed);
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

        if pp.is_some() || tg.is_some() {
            let is_live = is_strata_prompt
                || low.contains("[status]")
                || low.contains("thinking:")
                || low.contains("answering:")
                || low.contains("generating")
                || low.contains("decoding")
                || low.contains("streaming")
                || low.contains("prefilling")
                || low.contains("progress");
            let is_done = low.contains("done")
                || low.contains("completed")
                || low.contains("finished")
                || low.contains("eval time")
                || low.contains("total");
            if is_live && !is_done {
                self.metrics.active = true;
            } else if tg.is_some() {
                self.metrics.active = false;
            } else if pp.is_some() && !is_done {
                self.metrics.active = true;
            }
        }

        self.metrics != prev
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
/// RustingStrata, PolyStrata, Strata, Basalt, and Maya output formats.
pub fn parse_speed_from_line(line: &str) -> (Option<f64>, Option<f64>) {
    let low = line.trim().to_ascii_lowercase();
    if low.is_empty() || is_ignored_control_line(&low) {
        return (None, None);
    }

    // 0. PolyStrata / Strata prefill progress:
    //    "[strata] reading the prompt: 11,374 of 11,375 tokens, 26 s so far"
    if let Some(pp) = parse_strata_prompt_pp(&low) {
        return (Some(pp), None);
    }

    if !contains_speed_unit(&low) {
        return (None, None);
    }

    // 1. Standard llama.cpp / ik_llama perf lines
    if low.contains("prompt eval time") {
        return (extract_rate_near_unit(&low), None);
    }
    if low.contains("eval time")
        && !low.contains("load time")
        && !low.contains("total time")
        && !low.contains("sampling time")
    {
        return (None, extract_rate_near_unit(&low));
    }

    // 2. Multi-segment lines (RustingStrata, PolyStrata, Strata, Basalt, Maya)
    let mut pp = None;
    let mut tg = None;
    for seg in low.split(['|', ';', ',']) {
        let s = seg.trim();
        if s.is_empty() || !contains_speed_unit(s) {
            continue;
        }
        let Some(rate) = extract_rate_near_unit(s) else {
            continue;
        };
        if segment_is_prefill(s) && !segment_is_decode(s) {
            pp = Some(rate);
        } else if segment_is_decode(s) {
            tg = Some(rate);
        } else if segment_is_prefill(s) {
            pp = Some(rate);
        }
    }
    if pp.is_some() || tg.is_some() {
        return (pp, tg);
    }

    // 3. Single-rate fallback (e.g. PolyStrata thinking/answering lines)
    if low.contains("load time") || low.contains("sampling time") || low.contains("total time") {
        return (None, None);
    }
    if let Some(rate) = extract_rate_near_unit(&low) {
        if segment_is_prefill(&low) && !segment_is_decode(&low) {
            return (Some(rate), None);
        }
        return (None, Some(rate));
    }

    (None, None)
}

fn parse_strata_prompt_pp(low: &str) -> Option<f64> {
    let rest = low
        .split_once("reading the prompt:")
        .or_else(|| low.split_once("reading prompt:"))
        .map(|(_, r)| r)?;
    let (tok_part, time_part) = rest.split_once("tokens,")?;
    let processed = parse_first_comma_number(tok_part)?;
    let secs = parse_first_comma_number(time_part)?;
    if processed > 0.0 && secs >= 0.25 {
        let rate = processed / secs;
        if rate.is_finite() && (0.05..=100_000.0).contains(&rate) {
            return Some(rate);
        }
    }
    None
}

fn parse_first_comma_number(slice: &str) -> Option<f64> {
    let start = slice.find(|c: char| c.is_ascii_digit())?;
    let mut buf = String::new();
    for ch in slice[start..].chars() {
        if ch.is_ascii_digit() || ch == '.' {
            buf.push(ch);
        } else if ch == ',' {
            continue;
        } else {
            break;
        }
    }
    buf.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn is_ignored_control_line(low: &str) -> bool {
    low.starts_with("[acc]")
        || low.starts_with("[launch]")
        || low.starts_with("[engine]")
        || low.starts_with("[env]")
        || low.starts_with("[routing set")
        || low.starts_with("[rpc")
        || low.starts_with("[lan rpc")
        || low.starts_with("[warn]")
        || low.starts_with("====")
}

fn contains_speed_unit(low: &str) -> bool {
    low.contains("tokens per second")
        || low.contains("tokens/sec")
        || low.contains("tokens/s")
        || low.contains("tok/sec")
        || low.contains("tok/s")
        || low.contains("t/s")
}

fn extract_rate_near_unit(low: &str) -> Option<f64> {
    const UNITS: [&str; 6] = [
        "tokens per second",
        "tokens/sec",
        "tokens/s",
        "tok/sec",
        "tok/s",
        "t/s",
    ];
    for unit in UNITS {
        let mut from = 0usize;
        while let Some(rel) = low[from..].find(unit) {
            let pos = from + rel;
            from = pos + unit.len();
            if pos > 0
                && low[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphabetic())
            {
                continue;
            }
            let prefix = low[..pos].trim_end();
            let num: String = prefix
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(v) = num.parse::<f64>()
                && v.is_finite()
                && (0.05..=100_000.0).contains(&v)
            {
                return Some(v);
            }
        }
    }
    None
}

fn has_word_or_key(s: &str, key: &str) -> bool {
    let mut from = 0usize;
    while let Some(rel) = s[from..].find(key) {
        let start = from + rel;
        let end = start + key.len();
        from = end;
        let left_ok = start == 0
            || !s[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphabetic());
        let right_ok = end == s.len()
            || !s[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic());
        if left_ok && right_ok {
            return true;
        }
    }
    false
}

fn segment_is_prefill(s: &str) -> bool {
    s.contains("prefill") || s.contains("prompt") || has_word_or_key(s, "pp")
}

fn segment_is_decode(s: &str) -> bool {
    s.contains("decode")
        || s.contains("eval")
        || s.contains("generat")
        || s.contains("completion")
        || s.contains("predicted")
        || has_word_or_key(s, "tg")
        || has_word_or_key(s, "gen")
}