//! Each core's running clock from cpufreq, as [`crate::clocks::CpuClocks`] (the shape the Windows reader
//! gives).
//!
//! - Threads: `/sys/devices/system/cpu/online`; the threads of one core share `topology/core_cpus_list`
//!   (older kernels: `thread_siblings_list`).
//! - Clock now: `cpufreq/scaling_cur_freq` (kHz). On Intel with `intel_pstate` and on AMD the kernel works
//!   it out from the CPU's APERF/MPERF counters, so turbo is in it, as on Windows.
//! - Rated clock: `cpufreq/base_frequency` (intel_pstate), else `cpuinfo_max_freq`.
//! - P- and E-cores: an Intel hybrid CPU lists its E-cores in `/sys/devices/cpu_atom/cpus`.

use super::{cpu_list, entries, read_num, read_trim};
use crate::clocks::{cores_from, CpuClocks};
use std::path::Path;

/// The clocks now, from cpufreq under `root`.
pub fn read(root: &Path) -> Result<CpuClocks, String> {
    let cpu = root.join("sys/devices/system/cpu");
    let online = match read_trim(&cpu.join("online")) {
        Some(s) => cpu_list(&s),
        None => entries(&cpu).iter().filter_map(|p| p.file_name()?.to_str()?.strip_prefix("cpu")?.parse().ok()).collect(),
    };
    let atom = read_trim(&root.join("sys/devices/cpu_atom/cpus")).map(|s| cpu_list(&s)).unwrap_or_default();
    let mut groups: Vec<(String, u8, Vec<u32>)> = Vec::new();
    let (mut base, mut perf) = (Vec::new(), Vec::new());
    for n in online {
        let dir = cpu.join(format!("cpu{n}"));
        let freq = dir.join("cpufreq");
        let Some(cur) = read_num(&freq.join("scaling_cur_freq")) else { continue };
        let rated = read_num(&freq.join("base_frequency")).or_else(|| read_num(&freq.join("cpuinfo_max_freq"))).filter(|v| *v > 0).unwrap_or(cur.max(1));
        let key = read_trim(&dir.join("topology/core_cpus_list")).or_else(|| read_trim(&dir.join("topology/thread_siblings_list"))).unwrap_or_else(|| n.to_string());
        let class = if atom.contains(&n) { 0 } else { 1 };
        match groups.iter_mut().find(|(k, _, _)| *k == key) {
            Some(g) => g.2.push(n),
            None => groups.push((key, class, vec![n])),
        }
        base.push((n, (rated / 1_000) as u32));
        perf.push((n, cur as f64 / rated as f64 * 100.0));
    }
    if groups.is_empty() {
        return Err("no CPU clocks: cpufreq isn't available here (a virtual machine, or no cpufreq driver)".into());
    }
    let topology: Vec<(u8, Vec<u32>)> = groups.into_iter().map(|(_, c, t)| (c, t)).collect();
    Ok(cores_from(&topology, &base, &perf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    #[test]
    fn hybrid_cores_from_the_x17_tree() {
        let t = Tree::from_text(fixtures::X17_R2);
        let c = read(t.root()).unwrap();
        let labels: Vec<&str> = c.cores.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, vec!["P0", "P1", "P2", "P3", "P4", "P5", "E0", "E1", "E2", "E3", "E4", "E5", "E6", "E7"]);
        assert_eq!(c.cores[0].threads, vec![0, 1], "a P-core's two threads");
        assert_eq!((c.cores[0].base_mhz, c.cores[0].mhz.round()), (2500, 4400.0), "the threads' average: 4.6 and 4.2 GHz");
        assert!(c.cores[6].efficient && c.cores[6].threads == vec![12]);
        assert_eq!((c.cores[6].base_mhz, c.cores[6].mhz.round()), (1800, 3300.0));
        assert_eq!(c.max_mhz.round(), 4700.0);
    }

    #[test]
    fn no_cpufreq_is_said() {
        let t = Tree::from_text("== sys/devices/system/cpu/online\n0-1\n== sys/devices/system/cpu/cpu0/topology/core_cpus_list\n0-1\n");
        assert!(read(t.root()).unwrap_err().contains("cpufreq"));
    }

    #[test]
    fn a_non_hybrid_cpu_has_c_labels() {
        let mut text = String::from("== sys/devices/system/cpu/online\n0-3\n");
        for n in 0..4 {
            text += &format!("== sys/devices/system/cpu/cpu{n}/topology/core_cpus_list\n{}\n== sys/devices/system/cpu/cpu{n}/cpufreq/scaling_cur_freq\n3000000\n== sys/devices/system/cpu/cpu{n}/cpufreq/cpuinfo_max_freq\n4000000\n", if n < 2 { "0-1" } else { "2-3" });
        }
        let t = Tree::from_text(&text);
        let c = read(t.root()).unwrap();
        assert_eq!(c.cores.iter().map(|c| (c.label.as_str(), c.mhz.round())).collect::<Vec<_>>(), vec![("C0", 3000.0), ("C1", 3000.0)]);
    }
}
