//! MODULE: src/runtime/gpu_types.rs
//! OWNS: Cross-platform GPU/RAM telemetry structs, multi-GPU & compute-app CSV parsers, and probe orchestrator.
//! DEPENDS_ON: platform::CommandExtPlatform, runtime::{gpu_win|gpu_linux}
//! INVARIANTS: Skips per-process LLM VRAM probing completely (`0 MiB`) when `llm_pids` is empty.
//! TESTS: tests/runtime_telemetry_tests.rs

use crate::platform::CommandExtPlatform;
use std::collections::HashSet;
use std::process::{Command, Stdio};

/// One detected local GPU adapter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GpuDeviceInfo {
    pub index: usize,
    pub used_mib: u64,
    pub total_mib: u64,
    pub name: String,
}

impl GpuDeviceInfo {
    /// Active-use threshold for displaying secondary local GPUs in the header (>= 256 MiB).
    pub fn is_actively_used(&self) -> bool {
        self.used_mib >= 256
    }

    pub fn usage_ratio(&self) -> f64 {
        if self.total_mib == 0 {
            0.0
        } else {
            (self.used_mib as f64 / self.total_mib as f64).clamp(0.0, 1.0)
        }
    }
}

/// Complete local GPU Dedicated + LLM + Shared + System RAM telemetry sample.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GpuVramInfo {
    pub used_mib: u64,
    pub total_mib: u64,
    pub llm_vram_mib: u64,
    pub shared_used_mib: u64,
    pub shared_total_mib: u64,
    pub sys_ram_used_mib: u64,
    pub sys_ram_total_mib: u64,
    pub name: String,
    pub devices: Vec<GpuDeviceInfo>,
}

impl GpuVramInfo {
    pub fn used_gb(&self) -> f64 {
        self.used_mib as f64 / 1024.0
    }

    pub fn total_gb(&self) -> f64 {
        self.total_mib as f64 / 1024.0
    }

    pub fn llm_gb(&self) -> f64 {
        self.llm_vram_mib as f64 / 1024.0
    }

    pub fn os_other_mib(&self) -> u64 {
        self.used_mib.saturating_sub(self.llm_vram_mib)
    }

    pub fn os_other_gb(&self) -> f64 {
        self.os_other_mib() as f64 / 1024.0
    }

    pub fn usage_ratio(&self) -> f64 {
        if self.total_mib == 0 {
            0.0
        } else {
            (self.used_mib as f64 / self.total_mib as f64).clamp(0.0, 1.0)
        }
    }

    pub fn llm_usage_ratio(&self) -> f64 {
        if self.total_mib == 0 {
            0.0
        } else {
            (self.llm_vram_mib as f64 / self.total_mib as f64).clamp(0.0, 1.0)
        }
    }

    pub fn shared_used_gb(&self) -> f64 {
        self.shared_used_mib as f64 / 1024.0
    }

    pub fn shared_total_gb(&self) -> f64 {
        self.shared_total_mib as f64 / 1024.0
    }

    /// Secondary local GPUs (index >= 1) currently holding >= 256 MiB VRAM.
    pub fn extra_active_gpus(&self) -> Vec<&GpuDeviceInfo> {
        self.devices
            .iter()
            .skip(1)
            .filter(|d| d.is_actively_used())
            .collect()
    }

    pub fn pooled_used_mib(&self) -> u64 {
        if self.devices.is_empty() {
            self.used_mib
        } else {
            self.devices.iter().map(|d| d.used_mib).sum()
        }
    }

    pub fn pooled_total_mib(&self) -> u64 {
        if self.devices.is_empty() {
            self.total_mib
        } else {
            self.devices.iter().map(|d| d.total_mib).sum()
        }
    }
}

/// Parses `nvidia-smi --query-gpu=memory.used,memory.total,name --format=csv,noheader,nounits`.
pub fn parse_nvidia_smi_csv(raw: &str) -> Vec<GpuDeviceInfo> {
    let mut devices = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() < 3 {
            continue;
        }
        let Ok(used) = parts[0].parse::<u64>() else {
            continue;
        };
        let Ok(total) = parts[1].parse::<u64>() else {
            continue;
        };
        if total == 0 {
            continue;
        }
        devices.push(GpuDeviceInfo {
            index: devices.len(),
            used_mib: used,
            total_mib: total,
            name: parts[2..].join(", "),
        });
    }
    devices
}

/// Parses `nvidia-smi --query-compute-apps=pid,used_gpu_memory --format=csv,noheader,nounits`
/// and sums dedicated MiB for PIDs inside `target_pids`.
pub fn parse_nvidia_smi_apps_csv(raw: &str, target_pids: &HashSet<u32>) -> u64 {
    if target_pids.is_empty() {
        return 0;
    }
    let mut sum = 0u64;
    for line in raw.lines() {
        let mut parts = line.split(',').map(str::trim);
        let Some(pid_s) = parts.next() else {
            continue;
        };
        let Some(mem_s) = parts.next() else {
            continue;
        };
        if let Ok(pid) = pid_s.parse::<u32>()
            && target_pids.contains(&pid)
            && let Ok(mib) = mem_s.parse::<u64>()
        {
            sum = sum.saturating_add(mib);
        }
    }
    sum
}

/// Extracts the numeric PID from a Windows PDH GPU Process Memory instance string (`pid_12345_luid_...`).
pub fn parse_pdh_instance_pid(instance: &str) -> Option<u32> {
    let rest = instance.trim().strip_prefix("pid_")?;
    let digits = rest.split('_').next()?;
    digits.parse::<u32>().ok().filter(|&p| p > 0)
}

fn query_nvidia_smi_devices() -> Vec<GpuDeviceInfo> {
    let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.used,memory.total,name",
            "--format=csv,noheader,nounits",
        ])
        .no_window()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_nvidia_smi_csv(&String::from_utf8_lossy(&out.stdout))
}

pub(super) fn query_nvidia_smi_llm_vram_mib(target_pids: &HashSet<u32>) -> u64 {
    if target_pids.is_empty() {
        return 0;
    }
    let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-compute-apps=pid,used_gpu_memory",
            "--format=csv,noheader,nounits",
        ])
        .no_window()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    parse_nvidia_smi_apps_csv(&String::from_utf8_lossy(&out.stdout), target_pids)
}

/// Probes local GPU Dedicated, LLM-attributed, Shared, and System RAM telemetry.
pub fn probe_local_gpu_vram(llm_pids: &HashSet<u32>) -> GpuVramInfo {
    let devices = query_nvidia_smi_devices();
    let mut info = GpuVramInfo::default();
    if let Some(primary) = devices.first() {
        info.used_mib = primary.used_mib;
        info.total_mib = primary.total_mib;
        info.name = primary.name.clone();
    }
    info.devices = devices;

    #[cfg(windows)]
    super::gpu_win::enrich_windows_gpu_memory(&mut info, llm_pids);

    #[cfg(not(windows))]
    super::gpu_linux::enrich_linux_gpu_memory(&mut info, llm_pids);

    if info.total_mib > 0 && info.llm_vram_mib > info.used_mib {
        info.llm_vram_mib = info.used_mib;
    }
    info
}