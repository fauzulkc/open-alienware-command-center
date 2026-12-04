//! CPU power from the powercap RAPL energy counters (`/sys/class/powercap/intel-rapl:*`, also on AMD since
//! Linux 5.11): the package, its cores, the built-in graphics ("uncore") and memory where the CPU measures it.
//! Power is the energy used between two reads over the time between them; a counter that wrapped
//! (`max_energy_range_uj`) is unwrapped.
//!
//! The counters (`energy_uj`) are readable by root only since Linux 5.10 (the PLATYPUS side channel,
//! CVE-2020-8694). Without root the reading says so; `packaging/linux/70-alien-cockpit.rules` has an opt-in
//! line that lets one group read them, commented out by default for that reason.
//!
//! Rails are named as Windows' energy meter names them (`rapl_package0_pkg`, `_pp0`, `_pp1`, `_dram`) so
//! [`crate::clocks::power_from`] reads both.

use super::{entries, read_err, read_num, read_trim};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone)]
struct Zone {
    rail: String,
    energy: PathBuf,
    range_uj: u64,
}

/// The Windows energy meter's rail name for a powercap zone `name`.
pub fn rail_name(zone: &str) -> Option<String> {
    Some(match zone.trim() {
        z if z.starts_with("package-") => format!("rapl_package{}_pkg", z.trim_start_matches("package-")),
        "core" => "rapl_package0_pp0".into(),
        "uncore" => "rapl_package0_pp1".into(),
        "dram" => "rapl_package0_dram".into(),
        "psys" => "rapl_psys".into(),
        _ => return None,
    })
}

/// Energy used between two counter values, µJ, unwrapping one wrap of a counter that counts to `range`.
pub fn delta_uj(before: u64, after: u64, range: u64) -> u64 {
    if after >= before {
        after - before
    } else if range > before {
        range - before + after
    } else {
        0
    }
}

pub struct Rapl {
    zones: Vec<Zone>,
    last: Option<(Instant, Vec<Option<u64>>)>,
}

impl Rapl {
    /// The RAPL zones under `root` (package zones and their sub-zones).
    pub fn open(root: &Path) -> Rapl {
        let mut zones = Vec::new();
        for dir in entries(&root.join("sys/class/powercap")) {
            let fname = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // intel-rapl:0 (package), intel-rapl:0:0 (its sub-zones); not the "intel-rapl" control type itself
            // nor intel-rapl-mmio (a second view of the same package).
            // (`intel-rapl_0` where a fixture tree runs on Windows.)
            if !(fname.starts_with("intel-rapl:") || fname.starts_with("intel-rapl_")) {
                continue;
            }
            let Some(rail) = read_trim(&dir.join("name")).and_then(|n| rail_name(&n)) else { continue };
            if zones.iter().any(|z: &Zone| z.rail == rail) {
                continue;
            }
            let range_uj = read_num(&dir.join("max_energy_range_uj")).and_then(|v| u64::try_from(v).ok()).unwrap_or(0);
            zones.push(Zone { rail, energy: dir.join("energy_uj"), range_uj });
        }
        let rank = |r: &str| ["_pkg", "_pp0", "_pp1", "_dram", "_psys"].iter().position(|s| r.ends_with(s)).unwrap_or(9);
        zones.sort_by(|a, b| rank(&a.rail).cmp(&rank(&b.rail)).then_with(|| a.rail.cmp(&b.rail)));
        Rapl { zones, last: None }
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    /// Each rail's power since the last call, W, lower-cased Windows names. The first call only starts the
    /// count (empty). `Err` when no counter can be read (no RAPL, or not root).
    pub fn read(&mut self) -> Result<Vec<(String, f64)>, String> {
        if self.zones.is_empty() {
            return Err("no RAPL energy counters (powercap) on this system".into());
        }
        let mut errors = Vec::new();
        let now: Vec<Option<u64>> = self
            .zones
            .iter()
            .map(|z| match read_err(&z.energy) {
                Ok(s) => s.parse().ok(),
                Err(e) => {
                    errors.push(e);
                    None
                }
            })
            .collect();
        if now.iter().all(Option::is_none) {
            return Err(errors.into_iter().next().map(|e| format!("CPU power: {e} (Linux restricts the energy counters to root; see packaging/linux/70-alien-cockpit.rules)")).unwrap_or_default());
        }
        let t = Instant::now();
        let out = match &self.last {
            Some((t0, before)) => {
                let secs = t.duration_since(*t0).as_secs_f64().max(1e-3);
                self.zones.iter().zip(before.iter().zip(&now)).filter_map(|(z, (b, a))| Some((z.rail.clone(), delta_uj((*b)?, (*a)?, z.range_uj) as f64 / 1e6 / secs))).collect()
            }
            None => Vec::new(),
        };
        self.last = Some((t, now));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    #[test]
    fn zones_are_named_as_on_windows_and_power_is_energy_over_time() {
        let t = Tree::from_text(fixtures::X17_R2);
        let mut r = Rapl::open(t.root());
        let rails: Vec<&str> = r.zones.iter().map(|z| z.rail.as_str()).collect();
        assert_eq!(rails, vec!["rapl_package0_pkg", "rapl_package0_pp0", "rapl_package0_pp1", "rapl_psys"], "intel-rapl-mmio is skipped");
        assert!(r.read().unwrap().is_empty(), "the first read starts the count");
        let pkg = t.get("sys/class/powercap/intel-rapl:0/energy_uj").parse::<u64>().unwrap();
        t.put("sys/class/powercap/intel-rapl:0/energy_uj", &(pkg + 45_000_000).to_string());
        r.last.as_mut().unwrap().0 -= std::time::Duration::from_secs(1);
        let w = r.read().unwrap();
        let pkg_w = w.iter().find(|(n, _)| n == "rapl_package0_pkg").unwrap().1;
        assert!((pkg_w - 45.0).abs() < 1.0, "{pkg_w}");
    }

    #[test]
    fn a_wrapped_counter_and_rails_by_name() {
        assert_eq!(delta_uj(100, 250, 1_000), 150);
        assert_eq!(delta_uj(900, 50, 1_000), 150, "wrapped once");
        assert_eq!(delta_uj(900, 50, 0), 0, "no range: not guessed");
        assert_eq!(rail_name("package-1").as_deref(), Some("rapl_package1_pkg"));
        assert_eq!(rail_name("mystery"), None);
    }

    #[test]
    fn unreadable_counters_say_why() {
        let mut r = Rapl::open(Tree::new().root());
        assert!(r.read().unwrap_err().contains("no RAPL"));
        let t = Tree::from_text("== sys/class/powercap/intel-rapl:0/name\npackage-0\n");
        let e = Rapl::open(t.root()).read().unwrap_err();
        assert!(e.contains("energy_uj") && e.contains("root"), "{e}");
    }
}
