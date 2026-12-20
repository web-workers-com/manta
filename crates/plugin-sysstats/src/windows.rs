//! The Windows sampler: processor times per core from the kernel
//! (`NtQuerySystemInformation`, what Task Manager reads), memory from
//! `GlobalMemoryStatusEx` and `GetPerformanceInfo`, the processor's name
//! from the registry. No GPU load: its counters need a query service of
//! their own.
//!
//! The fields carry Activity Monitor's names (see [`crate::sample`]);
//! here they hold the nearest Windows figures:
//! - "wired" is the kernel's memory that can't be paged out (the
//!   nonpaged pool);
//! - "app" is the rest of what is in use (total minus available, the
//!   "In use" of Task Manager);
//! - nothing is "compressed" (Windows counts compressed memory as part
//!   of what is in use);
//! - the pressure is "critical" when Windows itself signals low memory,
//!   "warning" from 90 % in use.

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Memory::{
    CreateMemoryResourceNotification, LowMemoryResourceNotification,
    QueryMemoryResourceNotification,
};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::sample::{CpuTicks, HostInfo, MemInfo, Pressure, RawSample, Sampler};

/// `SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION`: times in 100 ns since
/// boot; the kernel time includes the idle time.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CoreTimes {
    idle: i64,
    kernel: i64,
    user: i64,
    dpc: i64,
    interrupt: i64,
    interrupts: u32,
}

/// `SystemProcessorPerformanceInformation`.
const PROCESSOR_PERFORMANCE: u32 = 8;
/// More cores than any PC has (the kernel answers for the caller's
/// processor group, at most 64).
const MAX_CORES: usize = 256;

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, info: *mut CoreTimes, len: u32, got: *mut u32) -> i32;
}

pub struct WindowsSampler;

impl Sampler for WindowsSampler {
    fn info(&mut self) -> HostInfo {
        HostInfo {
            chip: chip_name(),
            ..HostInfo::default()
        }
    }

    fn sample(&mut self) -> RawSample {
        RawSample {
            cpu: core_ticks(),
            mem: memory(),
            gpu: None,
        }
    }
}

/// 100 ns since boot as ticks of 10 ms, wrapping like the 32-bit counters
/// the tracker expects.
pub fn ticks(time: i64) -> u32 {
    (time.max(0) / 100_000) as u32
}

/// One core's times as ticks: the idle time is part of the kernel time.
fn core(t: &CoreTimes) -> CpuTicks {
    CpuTicks::new(
        ticks(t.user),
        ticks(t.kernel.saturating_sub(t.idle)),
        ticks(t.idle),
        0,
    )
}

fn core_ticks() -> Vec<CpuTicks> {
    let mut cores = vec![CoreTimes::default(); MAX_CORES];
    let mut got = 0u32;
    // SAFETY: the buffer is as large as said; the kernel says how much of
    // it it filled.
    let status = unsafe {
        NtQuerySystemInformation(
            PROCESSOR_PERFORMANCE,
            cores.as_mut_ptr(),
            (cores.len() * std::mem::size_of::<CoreTimes>()) as u32,
            &mut got,
        )
    };
    if status < 0 {
        return Vec::new();
    }
    cores.truncate(got as usize / std::mem::size_of::<CoreTimes>());
    cores.iter().map(core).collect()
}

/// The memory figures from what Windows reports: total and available
/// physical memory, the nonpaged pool, the share in use (0–100) and
/// whether Windows signals low memory.
pub fn mem_info(total: u64, available: u64, nonpaged: u64, load: u32, low: bool) -> MemInfo {
    let used = total.saturating_sub(available);
    let wired = nonpaged.min(used);
    MemInfo {
        total,
        app: used - wired,
        wired,
        compressed: 0,
        swap_used: None,
        pressure: Some(if low {
            Pressure::Critical
        } else if load >= 90 {
            Pressure::Warning
        } else {
            Pressure::Normal
        }),
    }
}

fn memory() -> Option<MemInfo> {
    // SAFETY: structures of the size they say; the notification handle is
    // closed again.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return None;
        }
        let mut perf: PERFORMANCE_INFORMATION = std::mem::zeroed();
        let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
        let nonpaged = if GetPerformanceInfo(&mut perf, size) != 0 {
            (perf.KernelNonpaged as u64).saturating_mul(perf.PageSize as u64)
        } else {
            0
        };
        let mut low = 0;
        let notification = CreateMemoryResourceNotification(LowMemoryResourceNotification);
        if !notification.is_null() {
            QueryMemoryResourceNotification(notification, &mut low);
            CloseHandle(notification);
        }
        Some(mem_info(
            status.ullTotalPhys,
            status.ullAvailPhys,
            nonpaged,
            status.dwMemoryLoad,
            low != 0,
        ))
    }
}

/// The processor's name as the registry has it ("AMD Ryzen 7 7840U …").
fn chip_name() -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let key = wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let value = wide("ProcessorNameString");
    let mut buf = [0u16; 256];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the buffer is as large as said.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let len = (bytes as usize / 2).min(buf.len());
    let name = String::from_utf16_lossy(&buf[..len]);
    let name = name.trim_end_matches('\0').trim().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_become_ticks() {
        assert_eq!(ticks(0), 0);
        assert_eq!(ticks(10_000_000), 100, "a second is 100 ticks");
        assert_eq!(ticks(-5), 0);
        // The idle time is taken out of the kernel time.
        let t = CoreTimes {
            idle: 30_000_000,
            kernel: 40_000_000,
            user: 20_000_000,
            ..CoreTimes::default()
        };
        assert_eq!(core(&t), CpuTicks::new(200, 100, 300, 0));
    }

    #[test]
    fn memory_figures() {
        let gb = 1u64 << 30;
        let m = mem_info(16 * gb, 6 * gb, gb, 62, false);
        assert_eq!((m.total, m.wired, m.app), (16 * gb, gb, 9 * gb));
        assert_eq!(m.used(), 10 * gb);
        assert_eq!(m.pressure, Some(Pressure::Normal));
        assert_eq!(
            mem_info(16 * gb, gb, gb, 93, false).pressure,
            Some(Pressure::Warning)
        );
        assert_eq!(
            mem_info(16 * gb, gb, gb, 93, true).pressure,
            Some(Pressure::Critical)
        );
        // Odd figures don't underflow.
        let odd = mem_info(gb, 2 * gb, 5 * gb, 0, false);
        assert_eq!((odd.app, odd.wired), (0, 0));
    }

    /// The machine the tests run on gives something plausible, and the
    /// load between two readings is one.
    #[test]
    fn this_machine() {
        let mut s = WindowsSampler;
        let first = s.sample();
        assert!(!first.cpu.is_empty());
        let mem = first.mem.expect("memory");
        assert!(mem.total > 0 && mem.used() <= mem.total);
        assert!(s.info().chip.is_some());
        std::thread::sleep(std::time::Duration::from_millis(300));
        let second = s.sample();
        let load = crate::sample::cpu_load(&first.cpu, &second.cpu).expect("a load");
        assert_eq!(load.per_core.len(), first.cpu.len());
        assert!((0.0..=1.0).contains(&load.total), "{load:?}");
    }
}
