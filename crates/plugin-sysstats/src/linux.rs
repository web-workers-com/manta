//! The Linux sampler: CPU ticks per core from `/proc/stat`, memory from
//! `/proc/meminfo`, memory pressure from `/proc/pressure/memory` (PSI,
//! where the kernel has it), the processor's name from `/proc/cpuinfo`.
//! No GPU load: there is no common counter for it.
//!
//! The fields carry Activity Monitor's names (see [`crate::sample`]);
//! here they hold the nearest Linux figures:
//! - "wired" is memory the kernel can't give back (unreclaimable slab,
//!   kernel stacks, page tables);
//! - "app" is the rest of what is in use (`MemTotal − MemAvailable`, the
//!   kernel's own estimate of what programs can't get);
//! - nothing is "compressed" (zram and zswap aren't counted apart).

use crate::sample::{CpuTicks, HostInfo, MemInfo, Pressure, RawSample, Sampler};

pub struct LinuxSampler;

impl Sampler for LinuxSampler {
    fn info(&mut self) -> HostInfo {
        HostInfo {
            chip: std::fs::read_to_string("/proc/cpuinfo")
                .ok()
                .and_then(|t| chip_name(&t)),
            ..HostInfo::default()
        }
    }

    fn sample(&mut self) -> RawSample {
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let mut mem = parse_meminfo(&read("/proc/meminfo"));
        if let Some(m) = mem.as_mut() {
            m.pressure = parse_pressure(&read("/proc/pressure/memory"));
        }
        RawSample {
            cpu: parse_stat(&read("/proc/stat")),
            mem,
            gpu: None,
        }
    }
}

/// `model name : AMD Ryzen 7 …` of the first processor.
pub fn chip_name(cpuinfo: &str) -> Option<String> {
    cpuinfo
        .lines()
        .find_map(|l| {
            let (key, value) = l.split_once(':')?;
            (key.trim() == "model name").then(|| value.trim().to_string())
        })
        .filter(|n| !n.is_empty())
}

/// The `cpuN` lines of `/proc/stat` (not the total `cpu` line): user,
/// nice, system, idle, iowait, irq, softirq, steal. Interrupt and stolen
/// time count as system, waiting for I/O as idle. The counters wrap like
/// the 32-bit ones the tracker expects.
pub fn parse_stat(stat: &str) -> Vec<CpuTicks> {
    stat.lines()
        .filter(|l| {
            l.strip_prefix("cpu")
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        })
        .filter_map(|l| {
            let v: Vec<u64> = l
                .split_whitespace()
                .skip(1)
                .map(|n| n.parse().unwrap_or(0))
                .collect();
            let at = |i: usize| v.get(i).copied().unwrap_or(0);
            (v.len() >= 4).then(|| {
                CpuTicks::new(
                    at(0) as u32,
                    (at(2) + at(5) + at(6) + at(7)) as u32,
                    (at(3) + at(4)) as u32,
                    at(1) as u32,
                )
            })
        })
        .collect()
}

/// `/proc/meminfo` (values in kB) as [`MemInfo`]; `None` without a total.
pub fn parse_meminfo(meminfo: &str) -> Option<MemInfo> {
    let kb = |key: &str| -> Option<u64> {
        meminfo.lines().find_map(|l| {
            let (k, rest) = l.split_once(':')?;
            (k == key).then(|| rest.split_whitespace().next()?.parse::<u64>().ok())?
        })
    };
    let bytes = |key: &str| kb(key).map(|v| v * 1024);
    let total = bytes("MemTotal").filter(|t| *t > 0)?;
    // Old kernels have no MemAvailable: free memory and caches stand in.
    let available = bytes("MemAvailable").unwrap_or_else(|| {
        ["MemFree", "Buffers", "Cached"]
            .iter()
            .filter_map(|k| bytes(k))
            .sum()
    });
    let used = total.saturating_sub(available);
    let wired = ["SUnreclaim", "KernelStack", "PageTables"]
        .iter()
        .filter_map(|k| bytes(k))
        .sum::<u64>()
        .min(used);
    let swap_used = match (bytes("SwapTotal"), bytes("SwapFree")) {
        (Some(t), Some(f)) if t > 0 => Some(t.saturating_sub(f)),
        _ => None,
    };
    Some(MemInfo {
        total,
        app: used - wired,
        wired,
        compressed: 0,
        swap_used,
        pressure: None,
    })
}

/// Memory pressure from PSI: the share of the last 10 s in which some
/// task waited for memory (`some avg10=…`). `None` without PSI.
pub fn parse_pressure(psi: &str) -> Option<Pressure> {
    let avg10: f32 = psi
        .lines()
        .find(|l| l.starts_with("some "))?
        .split_whitespace()
        .find_map(|f| f.strip_prefix("avg10="))?
        .parse()
        .ok()?;
    Some(if avg10 >= 40.0 {
        Pressure::Critical
    } else if avg10 >= 10.0 {
        Pressure::Warning
    } else {
        Pressure::Normal
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_ticks_per_core() {
        let stat = "cpu  100 5 50 1000 20 3 2 1 0 0\n\
                    cpu0 60 2 30 500 10 2 1 1 0 0\n\
                    cpu1 40 3 20 500 10 1 1 0 0 0\n\
                    intr 12345\nctxt 1\n";
        assert_eq!(
            parse_stat(stat),
            vec![CpuTicks::new(60, 34, 510, 2), CpuTicks::new(40, 22, 510, 3)]
        );
        assert!(parse_stat("").is_empty());
    }

    #[test]
    fn memory_as_the_fields_mean_it() {
        let meminfo = "MemTotal:       16000000 kB\nMemFree:         1000000 kB\n\
                       MemAvailable:   10000000 kB\nBuffers:          200000 kB\n\
                       Cached:          5000000 kB\nSwapTotal:       2000000 kB\n\
                       SwapFree:        1500000 kB\nSUnreclaim:       300000 kB\n\
                       KernelStack:       20000 kB\nPageTables:       80000 kB\n";
        let m = parse_meminfo(meminfo).unwrap();
        let kb = 1024;
        assert_eq!(m.total, 16_000_000 * kb);
        assert_eq!(m.wired, 400_000 * kb);
        assert_eq!(m.used(), 6_000_000 * kb);
        assert_eq!(m.swap_used, Some(500_000 * kb));
        assert_eq!(m.compressed, 0);
        // No MemAvailable (old kernels), no swap.
        let old =
            parse_meminfo("MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 250 kB\n")
                .unwrap();
        assert_eq!((old.used(), old.swap_used), (600 * kb, None));
        assert_eq!(parse_meminfo("MemFree: 1 kB\n"), None);
    }

    #[test]
    fn pressure_and_chip() {
        let psi = |v: &str| {
            format!("some avg10={v} avg60=0.00 avg300=0.00 total=1\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
        };
        assert_eq!(parse_pressure(&psi("0.00")), Some(Pressure::Normal));
        assert_eq!(parse_pressure(&psi("12.50")), Some(Pressure::Warning));
        assert_eq!(parse_pressure(&psi("55.10")), Some(Pressure::Critical));
        assert_eq!(parse_pressure(""), None);
        assert_eq!(
            chip_name("processor\t: 0\nmodel name\t: AMD Ryzen 7 7840U\nflags\t: fpu\n").as_deref(),
            Some("AMD Ryzen 7 7840U")
        );
        assert_eq!(chip_name("processor: 0\n"), None);
    }

    /// The real files of the machine the tests run on give something
    /// plausible.
    #[cfg(target_os = "linux")]
    #[test]
    fn this_machine() {
        let mut s = LinuxSampler;
        let sample = s.sample();
        assert!(!sample.cpu.is_empty());
        let mem = sample.mem.expect("memory");
        assert!(mem.total > 0 && mem.used() <= mem.total);
    }
}
