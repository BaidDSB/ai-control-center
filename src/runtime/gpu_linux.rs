//! MODULE: src/runtime/gpu_linux.rs
//! OWNS: Linux `/proc/meminfo`, DRM sysfs VRAM/GTT fallback, and `/proc/<pid>/fdinfo` LLM VRAM probing.
//! DEPENDS_ON: runtime::gpu_types
//! INVARIANTS: Never panics on missing DRM sysfs nodes; skips `/proc/<pid>/fdinfo` when `llm_pids` is empty.
//! TESTS: tests/runtime_telemetry_tests.rs

use super::gpu_types::{GpuVramInfo, query_nvidia_smi_llm_vram_mib};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

/// Populates Linux System RAM, DRM VRAM/GTT fallback, and per-process LLM VRAM.
pub(super) fn enrich_linux_gpu_memory(info: &mut GpuVramInfo, llm_pids: &HashSet<u32>) {
    if let Some((used, total)) = read_proc_meminfo_mib() {
        info.sys_ram_used_mib = used;
        info.sys_ram_total_mib = total;
    }

    if info.total_mib == 0 {
        fill_drm_sysfs_vram(info);
    }

    if !llm_pids.is_empty() {
        let nv = query_nvidia_smi_llm_vram_mib(llm_pids);
        info.llm_vram_mib = if nv > 0 {
            nv
        } else {
            query_drm_fdinfo_vram_mib(llm_pids)
        };
    }
}

fn read_proc_meminfo_mib() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kib = 0u64;
    let mut avail_kib = 0u64;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kib = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kib = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    if total_kib == 0 {
        return None;
    }
    let total_mib = total_kib / 1024;
    let used_mib = total_kib.saturating_sub(avail_kib) / 1024;
    Some((used_mib, total_mib))
}

fn read_u64_file(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
}

fn fill_drm_sysfs_vram(info: &mut GpuVramInfo) {
    let Ok(entries) = fs::read_dir("/sys/class/drm") else {
        return;
    };
    for ent in entries.flatten() {
        let dev = ent.path().join("device");
        let Some(total_b) = read_u64_file(&dev.join("mem_info_vram_total")) else {
            continue;
        };
        if total_b == 0 {
            continue;
        }
        let used_b = read_u64_file(&dev.join("mem_info_vram_used")).unwrap_or(0);
        info.total_mib = total_b / (1024 * 1024);
        info.used_mib = used_b / (1024 * 1024);
        if info.name.is_empty() {
            info.name = "Linux DRM GPU".to_string();
        }
        if let Some(gtt_tot) = read_u64_file(&dev.join("mem_info_gtt_total")) {
            info.shared_total_mib = gtt_tot / (1024 * 1024);
        }
        if let Some(gtt_used) = read_u64_file(&dev.join("mem_info_gtt_used")) {
            info.shared_used_mib = gtt_used / (1024 * 1024);
        }
        break;
    }
}

fn query_drm_fdinfo_vram_mib(llm_pids: &HashSet<u32>) -> u64 {
    let mut total_kib = 0u64;
    for &pid in llm_pids {
        let dir = format!("/proc/{pid}/fdinfo");
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut best_for_pid_kib = 0u64;
        for ent in entries.flatten() {
            let Ok(text) = fs::read_to_string(ent.path()) else {
                continue;
            };
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("drm-memory-vram:") {
                    let mut parts = rest.split_whitespace();
                    if let Some(val) = parts.next().and_then(|s| s.parse::<u64>().ok()) {
                        let unit = parts.next().unwrap_or("KiB");
                        let kib = if unit.eq_ignore_ascii_case("mib") {
                            val.saturating_mul(1024)
                        } else if unit.eq_ignore_ascii_case("gib") {
                            val.saturating_mul(1024 * 1024)
                        } else {
                            val
                        };
                        best_for_pid_kib = best_for_pid_kib.max(kib);
                    }
                }
            }
        }
        total_kib = total_kib.saturating_add(best_for_pid_kib);
    }
    total_kib / 1024
}