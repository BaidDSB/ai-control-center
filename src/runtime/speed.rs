use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InferencePhase {
    #[default]
    Idle,
    Prefilling,
    Generating,
}

impl InferencePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Prefilling => "prefilling",
            Self::Generating => "generating",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "prefilling" | "prefill" => Self::Prefilling,
            "generating" | "decode" | "decoding" => Self::Generating,
            _ => Self::Idle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Prefilling => "Prefill",
            Self::Generating => "Generating",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveSpeedSnapshot {
    pub phase: InferencePhase,
    pub pp_tok_s: Option<f32>,
    pub tg_tok_s: Option<f32>,
    pub prompt_tokens: Option<u32>,
    pub gen_tokens: Option<u32>,
    pub active_model: String,
    pub source: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlotProgress {
    pub is_processing: bool,
    pub n_decoded: Option<u32>,
    pub n_prompt_processed: Option<u32>,
    pub n_prompt_total: Option<u32>,
    pub prompt_per_second: Option<f32>,
    pub predicted_per_second: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SlotsPollResult {
    Ok(Vec<SlotProgress>),
    Unsupported,
    Unreachable,
}

#[derive(Clone, Debug, Default)]
pub struct LiveSpeedTracker {
    snap: LiveSpeedSnapshot,
    prev_slot_decoded: Option<(u32, Instant)>,
    prev_slot_prompt: Option<(u32, Instant)>,
    last_notify_at: Option<Instant>,
}

impl LiveSpeedTracker {
    pub fn snapshot(&self) -> LiveSpeedSnapshot {
        self.snap.clone()
    }

    pub fn reset(&mut self) {
        self.snap = LiveSpeedSnapshot::default();
        self.prev_slot_decoded = None;
        self.prev_slot_prompt = None;
    }

    pub fn set_active_model(&mut self, model: &str) {
        let trimmed = model.trim();
        if self.snap.active_model != trimmed {
            if !self.snap.active_model.is_empty() || trimmed.is_empty() {
                self.snap.phase = InferencePhase::Idle;
                self.snap.pp_tok_s = None;
                self.snap.tg_tok_s = None;
                self.snap.prompt_tokens = None;
                self.snap.gen_tokens = None;
                self.snap.source = "";
                self.prev_slot_decoded = None;
                self.prev_slot_prompt = None;
            }
            self.snap.active_model = trimmed.to_string();
        }
    }

    pub fn feed_line(&mut self, line: &str) -> bool {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return false;
        }
        let low = trimmed.to_ascii_lowercase();
        if low.starts_with("[launch]")
            || low.starts_with("[engine]")
            || low.starts_with("[env]")
            || low.starts_with("[routing set")
            || low.starts_with("[rpc")
            || low.starts_with("[lan rpc")
            || low.starts_with("[warn]")
            || low.starts_with("====")
        {
            return false;
        }

        let prev = self.snap.clone();

        // Start-of-turn cues (llama.cpp / ik_llama / strata / rustingstrata)
        if low.contains("slot launch_slot_:")
            || low.contains("new prompt, n_ctx_slot")
            || low.contains("prompt processing progress")
            || (low.contains("prefilling") && !low.contains("tok/s") && !low.contains("t/s"))
        {
            self.snap.phase = InferencePhase::Prefilling;
            self.snap.tg_tok_s = None;
            self.snap.gen_tokens = None;
            self.snap.source = "console";
        }

        // End-of-turn idle cues (keep last PP/TG locked)
        if low.contains("slot release:")
            || low.contains("all slots are idle")
            || low.contains("request completed")
        {
            self.snap.phase = InferencePhase::Idle;
            self.prev_slot_decoded = None;
            self.prev_slot_prompt = None;
        }

        // 1. Standard llama.cpp / ik_llama timing lines
        if low.contains("prompt eval time") {
            if let Some(rate) = extract_rate_near_unit(&low) {
                self.snap.pp_tok_s = Some(rate);
                self.snap.source = "console";
            }
            if let Some(toks) = extract_count_before_word(&low, &["tokens", "token"]) {
                self.snap.prompt_tokens = Some(toks);
            }
            return self.snap != prev;
        }
        if low.contains("eval time")
            && !low.contains("load time")
            && !low.contains("total time")
            && !low.contains("sampling time")
        {
            if let Some(rate) = extract_rate_near_unit(&low) {
                self.snap.tg_tok_s = Some(rate);
                self.snap.phase = InferencePhase::Idle;
                self.snap.source = "console";
                self.prev_slot_decoded = None;
                self.prev_slot_prompt = None;
            }
            if let Some(toks) = extract_count_before_word(&low, &["runs", "tokens", "token"]) {
                self.snap.gen_tokens = Some(toks);
            }
            return self.snap != prev;
        }

        // 2. General multi-engine speed lines (RustingStrata, PolyStrata, Strata, Basalt, Maya)
        if contains_speed_unit(&low) {
            let mut matched_any = false;
            let mut saw_pp = false;
            let mut saw_tg = false;

            for seg in low.split(['|', ';', ',']) {
                let s = seg.trim();
                if s.is_empty() || !contains_speed_unit(s) {
                    continue;
                }
                let Some(rate) = extract_rate_near_unit(s) else {
                    continue;
                };
                if segment_is_prefill(s) {
                    self.snap.pp_tok_s = Some(rate);
                    if let Some(toks) =
                        extract_count_before_word(s, &["tokens", "token", "tok", "prompt"])
                    {
                        self.snap.prompt_tokens = Some(toks);
                    }
                    saw_pp = true;
                    matched_any = true;
                } else if segment_is_decode(s) {
                    self.snap.tg_tok_s = Some(rate);
                    if let Some(toks) =
                        extract_count_before_word(s, &["tokens", "token", "tok", "runs", "gen"])
                    {
                        self.snap.gen_tokens = Some(toks);
                    }
                    saw_tg = true;
                    matched_any = true;
                }
            }

            // Fallback: single-value speed line mentioning prefill/decode elsewhere on the line
            if !matched_any
                && let Some(rate) = extract_rate_near_unit(&low)
            {
                if segment_is_prefill(&low) && !segment_is_decode(&low) {
                    self.snap.pp_tok_s = Some(rate);
                    saw_pp = true;
                    matched_any = true;
                } else if segment_is_decode(&low)
                    || low.contains("[status]")
                    || low.contains("speed")
                    || low.contains("generating")
                    || low.contains("streaming")
                {
                    self.snap.tg_tok_s = Some(rate);
                    saw_tg = true;
                    matched_any = true;
                }
            }

            if matched_any {
                self.snap.source = "console";
                let is_live_status = low.contains("[status]")
                    || low.contains("generating")
                    || low.contains("decoding")
                    || low.contains("streaming")
                    || low.contains("prefilling")
                    || low.contains("progress");
                let is_done = low.contains("done")
                    || low.contains("completed")
                    || low.contains("finished")
                    || low.contains("total");

                if is_live_status && !is_done {
                    if saw_tg {
                        self.snap.phase = InferencePhase::Generating;
                    } else if saw_pp {
                        self.snap.phase = InferencePhase::Prefilling;
                        self.snap.tg_tok_s = None;
                        self.snap.gen_tokens = None;
                    }
                } else if saw_tg {
                    self.snap.phase = InferencePhase::Idle;
                    self.prev_slot_decoded = None;
                    self.prev_slot_prompt = None;
                } else if saw_pp && !is_done {
                    self.snap.phase = InferencePhase::Prefilling;
                }
            }
        }

        self.snap != prev
    }

    pub fn update_from_slots(&mut self, slots: &[SlotProgress], now: Instant) -> bool {
        let prev = self.snap.clone();
        let active = slots.iter().find(|s| s.is_processing);

        if let Some(slot) = active {
            if let Some(pp) = slot.prompt_per_second.filter(|v| v.is_finite() && *v > 0.05) {
                self.snap.pp_tok_s = Some(pp);
                self.snap.source = "slots";
            }
            if let Some(pt) = slot.n_prompt_processed.filter(|&n| n > 0) {
                self.snap.prompt_tokens = Some(pt);
            }

            let decoded = slot.n_decoded.unwrap_or(0);
            if let Some(tg) = slot
                .predicted_per_second
                .filter(|v| v.is_finite() && *v > 0.05)
            {
                self.snap.phase = InferencePhase::Generating;
                self.snap.tg_tok_s = Some(tg);
                if decoded > 0 {
                    self.snap.gen_tokens = Some(decoded);
                }
                self.snap.source = "slots";
            } else if decoded > 0 {
                self.snap.phase = InferencePhase::Generating;
                self.snap.gen_tokens = Some(decoded);
                self.snap.source = "slots";
                if let Some((prev_n, prev_t)) = self.prev_slot_decoded {
                    let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                    if decoded > prev_n && dt >= 0.12 {
                        let inst = (decoded - prev_n) as f32 / dt;
                        if inst.is_finite() && (0.05..=50_000.0).contains(&inst) {
                            let smoothed = match self.snap.tg_tok_s {
                                Some(old) => old * 0.55 + inst * 0.45,
                                None => inst,
                            };
                            self.snap.tg_tok_s = Some(smoothed);
                        }
                        self.prev_slot_decoded = Some((decoded, now));
                    } else if decoded < prev_n {
                        self.prev_slot_decoded = Some((decoded, now));
                    }
                } else {
                    self.prev_slot_decoded = Some((decoded, now));
                }
            } else {
                // Still prefilling prompt tokens before first output token
                if self.snap.phase != InferencePhase::Prefilling {
                    self.snap.phase = InferencePhase::Prefilling;
                    self.snap.tg_tok_s = None;
                    self.snap.gen_tokens = None;
                }
                self.snap.source = "slots";
                self.prev_slot_decoded = None;
                if let Some(pp_n) = slot.n_prompt_processed {
                    if let Some((prev_n, prev_t)) = self.prev_slot_prompt {
                        let dt = now.saturating_duration_since(prev_t).as_secs_f32();
                        if pp_n > prev_n && dt >= 0.12 {
                            let inst = (pp_n - prev_n) as f32 / dt;
                            if inst.is_finite() && (0.05..=100_000.0).contains(&inst) {
                                self.snap.pp_tok_s = Some(inst);
                            }
                            self.prev_slot_prompt = Some((pp_n, now));
                        } else if pp_n < prev_n {
                            self.prev_slot_prompt = Some((pp_n, now));
                        }
                    } else {
                        self.prev_slot_prompt = Some((pp_n, now));
                    }
                }
            }
        } else {
            self.prev_slot_decoded = None;
            self.prev_slot_prompt = None;
            if self.snap.phase != InferencePhase::Idle {
                // Lock the final PP / TG numbers in Idle state
                self.snap.phase = InferencePhase::Idle;
            }
        }

        self.snap != prev
    }

    fn should_notify_root(&mut self, now: Instant) -> bool {
        match self.last_notify_at {
            Some(prev) if now.saturating_duration_since(prev).as_millis() < 180 => false,
            _ => {
                self.last_notify_at = Some(now);
                true
            }
        }
    }
}

fn contains_speed_unit(low: &str) -> bool {
    low.contains("tokens per second")
        || low.contains("tok/s")
        || low.contains("t/s")
        || low.contains("tokens/s")
        || low.contains("tok/sec")
        || low.contains("tokens/sec")
}

fn extract_rate_near_unit(low: &str) -> Option<f32> {
    let units = [
        "tokens per second",
        "tokens/sec",
        "tokens/s",
        "tok/sec",
        "tok/s",
        "t/s",
    ];
    for unit in units {
        let mut search_from = 0usize;
        while let Some(rel) = low[search_from..].find(unit) {
            let pos = search_from + rel;
            search_from = pos + unit.len();
            // Reject false unit suffixes like "gb/s" or "mb/s" (only relevant for "t/s")
            if pos > 0 {
                let prev_ch = low[..pos].chars().next_back().unwrap_or(' ');
                if prev_ch.is_ascii_alphabetic() {
                    continue;
                }
            }
            let prefix = low[..pos].trim_end();
            let num_slice: String = prefix
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(val) = num_slice.parse::<f32>()
                && val.is_finite()
                && (0.05..=100_000.0).contains(&val)
            {
                return Some(val);
            }
        }
    }
    None
}

fn extract_count_before_word(low: &str, words: &[&str]) -> Option<u32> {
    for word in words {
        let mut search_from = 0usize;
        while let Some(rel) = low[search_from..].find(word) {
            let pos = search_from + rel;
            let after = pos + word.len();
            search_from = after;
            if after < low.len() {
                let next_ch = low[after..].chars().next().unwrap_or(' ');
                if next_ch.is_ascii_alphabetic() || next_ch == '/' {
                    continue;
                }
            }
            let prefix = low[..pos].trim_end();
            let digits: String = prefix
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(n) = digits.parse::<u32>()
                && n > 0
            {
                return Some(n);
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

static BACKEND_SPEED: OnceLock<Mutex<LiveSpeedTracker>> = OnceLock::new();

fn speed_lock() -> &'static Mutex<LiveSpeedTracker> {
    BACKEND_SPEED.get_or_init(|| Mutex::new(LiveSpeedTracker::default()))
}

pub fn backend_speed_snapshot() -> LiveSpeedSnapshot {
    speed_lock()
        .lock()
        .map(|g| g.snapshot())
        .unwrap_or_default()
}

pub fn is_backend_speed_active() -> bool {
    speed_lock()
        .lock()
        .map(|g| g.snap.phase != InferencePhase::Idle)
        .unwrap_or(false)
}

pub fn reset_backend_speed() {
    if let Ok(mut g) = speed_lock().lock() {
        g.reset();
    }
}

pub fn set_backend_speed_model(model: &str) {
    if let Ok(mut g) = speed_lock().lock() {
        g.set_active_model(model);
    }
}

pub fn feed_backend_speed_line(line: &str) -> bool {
    if let Ok(mut g) = speed_lock().lock() {
        let changed = g.feed_line(line);
        if changed && g.should_notify_root(Instant::now()) {
            return true;
        }
    }
    false
}

pub fn update_backend_speed_from_slots(slots: &[SlotProgress]) -> bool {
    if let Ok(mut g) = speed_lock().lock() {
        return g.update_from_slots(slots, Instant::now());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parses_llama_cpp_prompt_and_decode_and_locks_speeds_when_idle() {
        let mut tr = LiveSpeedTracker::default();
        tr.feed_line("slot launch_slot_: id 0 | task 12 | processing task");
        assert_eq!(tr.snapshot().phase, InferencePhase::Prefilling);

        assert!(tr.feed_line(
            "llama_perf_context_print: prompt eval time =   512.34 ms /   200 tokens (    2.56 ms per token,   390.37 tokens per second)"
        ));
        assert!(tr.feed_line(
            "llama_perf_context_print:        eval time =  3456.78 ms /   220 runs   (   15.71 ms per token,    63.64 tokens per second)"
        ));

        let snap = tr.snapshot();
        assert_eq!(snap.phase, InferencePhase::Idle);
        assert!((snap.pp_tok_s.unwrap() - 390.37).abs() < 0.05);
        assert!((snap.tg_tok_s.unwrap() - 63.64).abs() < 0.05);
        assert_eq!(snap.prompt_tokens, Some(200));
        assert_eq!(snap.gen_tokens, Some(220));
    }

    #[test]
    fn parses_rustingstrata_and_polystrata_lines() {
        let mut tr = LiveSpeedTracker::default();
        assert!(tr.feed_line("[status] prefilling 512/1024 tok (335.3 tok/s)"));
        assert_eq!(tr.snapshot().phase, InferencePhase::Prefilling);
        assert!((tr.snapshot().pp_tok_s.unwrap() - 335.3).abs() < 0.1);

        assert!(tr.feed_line("[status] generating 140 tok @ 63.9 tok/s"));
        assert_eq!(tr.snapshot().phase, InferencePhase::Generating);
        assert!((tr.snapshot().tg_tok_s.unwrap() - 63.9).abs() < 0.1);

        assert!(tr.feed_line("completed: 1024 prompt (340.5 tok/s) | 256 decode (48.2 t/s)"));
        let snap = tr.snapshot();
        assert_eq!(snap.phase, InferencePhase::Idle);
        assert!((snap.pp_tok_s.unwrap() - 340.5).abs() < 0.1);
        assert!((snap.tg_tok_s.unwrap() - 48.2).abs() < 0.1);
    }

    #[test]
    fn slots_poller_computes_live_midstream_rate_and_locks_on_finish() {
        let mut tr = LiveSpeedTracker::default();
        let t0 = Instant::now();
        let s1 = vec![SlotProgress {
            is_processing: true,
            n_decoded: Some(10),
            n_prompt_processed: Some(512),
            n_prompt_total: Some(512),
            prompt_per_second: Some(320.0),
            predicted_per_second: None,
        }];
        tr.update_from_slots(&s1, t0);
        assert_eq!(tr.snapshot().phase, InferencePhase::Generating);
        assert!((tr.snapshot().pp_tok_s.unwrap() - 320.0).abs() < 0.1);

        let s2 = vec![SlotProgress {
            is_processing: true,
            n_decoded: Some(40),
            n_prompt_processed: Some(512),
            n_prompt_total: Some(512),
            prompt_per_second: Some(320.0),
            predicted_per_second: None,
        }];
        tr.update_from_slots(&s2, t0 + Duration::from_millis(500));
        let tg = tr.snapshot().tg_tok_s.expect("live tg rate");
        assert!((tg - 60.0).abs() < 1.0);

        // Idle locks both PP & TG
        let s3 = vec![SlotProgress {
            is_processing: false,
            ..Default::default()
        }];
        tr.update_from_slots(&s3, t0 + Duration::from_secs(1));
        assert_eq!(tr.snapshot().phase, InferencePhase::Idle);
        assert!((tr.snapshot().pp_tok_s.unwrap() - 320.0).abs() < 0.1);
        assert!((tr.snapshot().tg_tok_s.unwrap() - 60.0).abs() < 1.0);
    }
}