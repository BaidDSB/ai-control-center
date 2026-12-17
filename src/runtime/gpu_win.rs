//! MODULE: src/runtime/gpu_win.rs
//! OWNS: Windows PDH WDDM Shared GPU + per-process LLM Dedicated VRAM + `GlobalMemoryStatusEx` FFI.
//! DEPENDS_ON: runtime::gpu_types
//! INVARIANTS: `PDH_FMT_LARGE` MUST be `0x0000_0400` (never `0x0200` double); zero child spawns.
//! TESTS: tests/runtime_telemetry_tests.rs

use super::gpu_types::{GpuVramInfo, parse_pdh_instance_pid, query_nvidia_smi_llm_vram_mib};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

const PDH_FMT_LARGE: u32 = 0x0000_0400;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

#[repr(C)]
struct PdhFmtCounterValue {
    c_status: u32,
    _pad: u32,
    large_value: i64,
}

#[repr(C)]
struct PdhFmtCounterValueItemW {
    sz_name: *mut u16,
    fmt_value: PdhFmtCounterValue,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(
        sz_data_source: *const u16,
        dw_user_data: usize,
        ph_query: *mut *mut c_void,
    ) -> u32;
    fn PdhAddEnglishCounterW(
        h_query: *mut c_void,
        sz_full_counter_path: *const u16,
        dw_user_data: usize,
        ph_counter: *mut *mut c_void,
    ) -> u32;
    fn PdhCollectQueryData(h_query: *mut c_void) -> u32;
    fn PdhGetFormattedCounterArrayW(
        h_counter: *mut c_void,
        dw_format: u32,
        lpdw_buffer_size: *mut u32,
        lpdw_item_count: *mut u32,
        item_buffer: *mut PdhFmtCounterValueItemW,
    ) -> u32;
    fn PdhCloseQuery(h_query: *mut c_void) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
}

/// Populates Windows System RAM, WDDM Shared GPU memory, and per-process LLM Dedicated VRAM.
pub(super) fn enrich_windows_gpu_memory(info: &mut GpuVramInfo, llm_pids: &HashSet<u32>) {
    if let Some((ram_used, ram_total)) = query_system_ram_mib() {
        info.sys_ram_used_mib = ram_used;
        info.sys_ram_total_mib = ram_total;
        info.shared_total_mib = ram_total / 2;
    }

    let pdh = query_pdh_gpu_counters(llm_pids);

    if let Some((ded_mib, shared_mib)) = select_adapter(&pdh.adapters, info.used_mib) {
        info.shared_used_mib = shared_mib;
        if info.total_mib == 0 && ded_mib > 0 {
            info.used_mib = ded_mib;
        }
    }

    if !llm_pids.is_empty() {
        info.llm_vram_mib = if pdh.llm_ded_mib > 0 {
            pdh.llm_ded_mib
        } else {
            query_nvidia_smi_llm_vram_mib(llm_pids)
        };
    }
}

struct PdhGpuResult {
    adapters: Vec<(u64, u64)>, // (dedicated_mib, shared_mib)
    llm_ded_mib: u64,
}

fn select_adapter(adapters: &[(u64, u64)], nv_ded_mib: u64) -> Option<(u64, u64)> {
    if adapters.is_empty() {
        return None;
    }
    if nv_ded_mib > 0 {
        adapters
            .iter()
            .copied()
            .min_by_key(|(ded, _)| ded.abs_diff(nv_ded_mib))
    } else {
        adapters.iter().copied().max_by_key(|(ded, _)| *ded)
    }
}

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_wide_ptr(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while len < 512 {
        if unsafe { *ptr.add(len) } == 0 {
            break;
        }
        len += 1;
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf16_lossy(slice)
}

fn collect_counter_array(counter: *mut c_void) -> Vec<(String, u64)> {
    if counter.is_null() {
        return Vec::new();
    }
    let mut buf_size: u32 = 0;
    let mut item_count: u32 = 0;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_LARGE,
            &mut buf_size,
            &mut item_count,
            std::ptr::null_mut(),
        )
    };
    if status != PDH_MORE_DATA || buf_size == 0 || item_count == 0 {
        return Vec::new();
    }

    let u64_len = (buf_size as usize).div_ceil(std::mem::size_of::<u64>());
    let mut aligned_buf = vec![0u64; u64_len];
    let item_ptr = aligned_buf.as_mut_ptr().cast::<PdhFmtCounterValueItemW>();
    let status2 = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_LARGE,
            &mut buf_size,
            &mut item_count,
            item_ptr,
        )
    };
    if status2 != 0 {
        return Vec::new();
    }

    let items = unsafe { std::slice::from_raw_parts(item_ptr, item_count as usize) };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if item.fmt_value.c_status == 0 && item.fmt_value.large_value >= 0 {
            let name = read_wide_ptr(item.sz_name);
            let mib = (item.fmt_value.large_value as u64) / (1024 * 1024);
            out.push((name, mib));
        }
    }
    out
}

fn query_pdh_gpu_counters(llm_pids: &HashSet<u32>) -> PdhGpuResult {
    let mut result = PdhGpuResult {
        adapters: Vec::new(),
        llm_ded_mib: 0,
    };

    let mut query: *mut c_void = std::ptr::null_mut();
    if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 || query.is_null() {
        return result;
    }

    let ded_path = wide_nul(r"\GPU Adapter Memory(*)\Dedicated Usage");
    let shd_path = wide_nul(r"\GPU Adapter Memory(*)\Shared Usage");
    let proc_path = wide_nul(r"\GPU Process Memory(*)\Dedicated Usage");

    let mut h_ded: *mut c_void = std::ptr::null_mut();
    let mut h_shd: *mut c_void = std::ptr::null_mut();
    let mut h_proc: *mut c_void = std::ptr::null_mut();

    let _ = unsafe { PdhAddEnglishCounterW(query, ded_path.as_ptr(), 0, &mut h_ded) };
    let _ = unsafe { PdhAddEnglishCounterW(query, shd_path.as_ptr(), 0, &mut h_shd) };
    if !llm_pids.is_empty() {
        let _ = unsafe { PdhAddEnglishCounterW(query, proc_path.as_ptr(), 0, &mut h_proc) };
    }

    if unsafe { PdhCollectQueryData(query) } == 0 {
        let mut by_adapter: HashMap<String, (u64, u64)> = HashMap::new();
        for (name, mib) in collect_counter_array(h_ded) {
            by_adapter.entry(name).or_default().0 = mib;
        }
        for (name, mib) in collect_counter_array(h_shd) {
            by_adapter.entry(name).or_default().1 = mib;
        }
        result.adapters = by_adapter.into_values().collect();

        if !llm_pids.is_empty() && !h_proc.is_null() {
            for (inst, mib) in collect_counter_array(h_proc) {
                if let Some(pid) = parse_pdh_instance_pid(&inst)
                    && llm_pids.contains(&pid)
                {
                    result.llm_ded_mib = result.llm_ded_mib.saturating_add(mib);
                }
            }
        }
    }

    unsafe {
        PdhCloseQuery(query);
    }
    result
}

fn query_system_ram_mib() -> Option<(u64, u64)> {
    let mut mem = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    if unsafe { GlobalMemoryStatusEx(&mut mem) } == 0 || mem.ull_total_phys == 0 {
        return None;
    }
    let total_mib = mem.ull_total_phys / (1024 * 1024);
    let used_mib = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys) / (1024 * 1024);
    Some((used_mib, total_mib))
}