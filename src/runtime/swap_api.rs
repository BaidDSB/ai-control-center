//! MODULE: src/runtime/swap_api.rs
//! OWNS: `llama-swap` HTTP helpers (`/running`, Soft Unload, `/upstream/<alias>/`, `/ui`) and `/slots` speed.
//! DEPENDS_ON: platform::normalize_probe_host, runtime::http_local
//! INVARIANTS: Soft Unload falls back cleanly `POST /api/models/unload` -> `GET /unload` -> `POST /unload`.
//! TESTS: tests/runtime_telemetry_tests.rs

use super::http_local::{
    extract_json_bool, extract_json_f64, extract_json_string, http_local_request,
};
use crate::platform::normalize_probe_host;

/// Active model entry reported by `llama-swap` `GET /running`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningModelInfo {
    pub model: String,
    pub state: String,
}

/// Builds the browser URL for `llama-swap`'s built-in dashboard.
pub fn llama_swap_ui_url(host: &str, port: u16) -> String {
    let norm = normalize_probe_host(host);
    format!("http://{norm}:{port}/ui")
}

/// Polls `GET /running` on `llama-swap`, returning `None` if unreachable.
pub fn poll_llama_swap_running(host: &str, port: u16) -> Option<Vec<RunningModelInfo>> {
    let resp = http_local_request("GET", host, port, "/running", None, None, 350).ok()?;
    if !(200..300).contains(&resp.status) {
        return None;
    }
    Some(parse_running_models_json(&resp.body))
}

fn parse_running_models_json(body: &str) -> Vec<RunningModelInfo> {
    let mut out = Vec::new();
    let trimmed = body.trim();
    let Some(arr_start) = trimmed.find('[') else {
        return out;
    };
    let Some(arr_end) = trimmed.rfind(']') else {
        return out;
    };
    let slice = &trimmed[arr_start + 1..arr_end];

    let mut depth = 0usize;
    let mut obj_start = None;
    for (idx, ch) in slice.char_indices() {
        match ch {
            '{' => {
                if depth == 0 {
                    obj_start = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(st) = obj_start.take()
                {
                    let obj = &slice[st..=idx];
                    let model = extract_json_string(obj, "model")
                        .or_else(|| extract_json_string(obj, "id"))
                        .or_else(|| extract_json_string(obj, "name"))
                        .unwrap_or_default();
                    let state =
                        extract_json_string(obj, "state").unwrap_or_else(|| "ready".to_string());
                    if !model.is_empty() {
                        out.push(RunningModelInfo { model, state });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Soft-unloads loaded models from `llama-swap` without shutting down the router process.
pub fn soft_unload_llama_swap(host: &str, port: u16) -> Result<String, String> {
    for (method, path) in [
        ("POST", "/api/models/unload"),
        ("GET", "/unload"),
        ("POST", "/unload"),
    ] {
        let resp = http_local_request(method, host, port, path, None, None, 10_000)?;
        if (200..300).contains(&resp.status) {
            return Ok(format!("Soft-unloaded via {method} {path}"));
        }
        if !matches!(resp.status, 404 | 405) {
            return Err(format!("{method} {path} returned HTTP {}", resp.status));
        }
    }
    Err("llama-swap did not accept any known unload endpoint".to_string())
}

/// Triggers model preload on a Secondary Peer `llama-swap` instance via `/upstream/<alias>/`.
pub fn trigger_peer_upstream_load(host: &str, port: u16, alias: &str) -> Result<(), String> {
    let encoded: String = alias
        .trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    let path = format!("/upstream/{encoded}/health");
    let resp = http_local_request("GET", host, port, &path, None, None, 20_000)?;
    if (200..500).contains(&resp.status) {
        Ok(())
    } else {
        Err(format!("Peer preload returned HTTP {}", resp.status))
    }
}

/// Polls `/slots` on `llama-server` for `(pp_tps, tg_tps, is_processing)`.
pub fn poll_llama_slots_speed(host: &str, port: u16) -> Option<(Option<f64>, Option<f64>, bool)> {
    let resp = http_local_request("GET", host, port, "/slots", None, None, 300).ok()?;
    if !(200..300).contains(&resp.status) {
        return None;
    }
    let pp = extract_json_f64(&resp.body, "prompt_per_second");
    let tg = extract_json_f64(&resp.body, "predicted_per_second");
    let busy = extract_json_bool(&resp.body, "is_processing").unwrap_or(false);
    if pp.is_some() || tg.is_some() || busy {
        Some((pp, tg, busy))
    } else {
        None
    }
}

/// Polls `/upstream/<alias>/slots` through `llama-swap` for live `(pp_tps, tg_tps, is_processing)`.
pub fn poll_llama_swap_slots_speed(
    host: &str,
    port: u16,
    alias: &str,
) -> Option<(Option<f64>, Option<f64>, bool)> {
    let encoded: String = alias
        .trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    if encoded.is_empty() {
        return None;
    }
    let path = format!("/upstream/{encoded}/slots");
    let resp = http_local_request("GET", host, port, &path, None, None, 300).ok()?;
    if !(200..300).contains(&resp.status) {
        return None;
    }
    let pp = extract_json_f64(&resp.body, "prompt_per_second");
    let tg = extract_json_f64(&resp.body, "predicted_per_second");
    let busy = extract_json_bool(&resp.body, "is_processing").unwrap_or(false);
    if pp.is_some() || tg.is_some() || busy {
        Some((pp, tg, busy))
    } else {
        None
    }
}
