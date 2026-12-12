//! Hybrid CPU core-set pinning (P-cores vs E-cores) via `SetThreadSelectedCpuSets`.
//!
//! Background pipeline compilation and DirectStorage decompression workers are
//! pinned to efficiency (E) cores when running on hybrid Intel/AMD CPUs so they
//! never starve the title's main/render threads on performance (P) cores.
//! Set `LARP_HYBRID_PIN=0` to disable.

use std::sync::OnceLock;

struct CpuTopology {
    e_cores: Vec<u32>,
    p_cores: Vec<u32>,
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HYBRID_PIN")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .is_none_or(|v| !matches!(v.as_str(), "0" | "off" | "false"))
    })
}

#[cfg(windows)]
fn topology() -> &'static CpuTopology {
    static TOPO: OnceLock<CpuTopology> = OnceLock::new();
    TOPO.get_or_init(|| {
        use windows_sys::Win32::System::SystemInformation::{
            GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
        };
        let mut len: u32 = 0;
        // SAFETY: query required buffer size with null pointer.
        unsafe {
            GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut len, std::ptr::null_mut(), 0);
        }
        if len == 0 {
            return CpuTopology {
                e_cores: Vec::new(),
                p_cores: Vec::new(),
            };
        }
        let count = (len as usize).div_ceil(std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>());
        let mut buf: Vec<SYSTEM_CPU_SET_INFORMATION> = vec![unsafe { std::mem::zeroed() }; count];
        let mut out_len: u32 = len;
        // SAFETY: buffer is sized for `len` bytes.
        let ok = unsafe {
            GetSystemCpuSetInformation(buf.as_mut_ptr(), len, &mut out_len, std::ptr::null_mut(), 0) != 0
        };
        if !ok {
            return CpuTopology {
                e_cores: Vec::new(),
                p_cores: Vec::new(),
            };
        }
        let actual = (out_len as usize) / std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>();
        let mut sets: Vec<(u32, u8)> = Vec::new();
        for item in buf.into_iter().take(actual) {
            if item.Type == 0 {
                // SAFETY: `CpuSet` is active when `Type == CpuSetInformation (0)`.
                let cs = unsafe { item.Anonymous.CpuSet };
                sets.push((cs.Id, cs.EfficiencyClass));
            }
        }
        let min_eff = sets.iter().map(|&(_, e)| e).min().unwrap_or(0);
        let max_eff = sets.iter().map(|&(_, e)| e).max().unwrap_or(0);
        if min_eff == max_eff {
            return CpuTopology {
                e_cores: Vec::new(),
                p_cores: Vec::new(),
            };
        }
        let e_cores: Vec<u32> = sets.iter().filter(|&&(_, e)| e == min_eff).map(|&(id, _)| id).collect();
        let p_cores: Vec<u32> = sets.iter().filter(|&&(_, e)| e > min_eff).map(|&(id, _)| id).collect();
        tracing::info!(
            p_cores = p_cores.len(),
            e_cores = e_cores.len(),
            "hybrid CPU detected: pinning background workers to E-cores"
        );
        CpuTopology { e_cores, p_cores }
    })
}

/// Pins the calling background worker thread to E-cores (on hybrid CPUs) and
/// sets `THREAD_PRIORITY_BELOW_NORMAL` so it never starves render threads.
pub fn pin_background_thread() {
    if !enabled() {
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, SetThreadSelectedCpuSets,
            THREAD_PRIORITY_BELOW_NORMAL,
        };
        let topo = topology();
        // SAFETY: `GetCurrentThread()` pseudo-handle is valid for the calling thread.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            if !topo.e_cores.is_empty() {
                SetThreadSelectedCpuSets(
                    GetCurrentThread(),
                    topo.e_cores.as_ptr(),
                    topo.e_cores.len() as u32,
                );
            }
        }
    }
}

/// Pins the calling latency-critical thread to P-cores on hybrid CPUs.
pub fn pin_performance_thread() {
    if !enabled() {
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadSelectedCpuSets};
        let topo = topology();
        if !topo.p_cores.is_empty() {
            // SAFETY: `GetCurrentThread()` pseudo-handle is valid for the calling thread.
            unsafe {
                SetThreadSelectedCpuSets(
                    GetCurrentThread(),
                    topo.p_cores.as_ptr(),
                    topo.p_cores.len() as u32,
                );
            }
        }
    }
}
