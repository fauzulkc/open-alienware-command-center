//! Linux's own records, read as plain files under a root directory (`/` on a real system), so every reader
//! here runs in tests on any system against a fixture tree ([`tree`]). Read-only, with one exception kept
//! apart and gated: nothing in this module writes anything.
//!
//! - [`hwmon`]: every hwmon device, the CPU package temperature (coretemp, k10temp, zenpower), the GPU's
//!   (amdgpu, nouveau) and NVMe drives'.
//! - [`cpu`]: each core's running clock from cpufreq, P- and E-cores from the hybrid PMUs.
//! - [`rapl`]: CPU package, core, built-in graphics and memory power from the powercap energy counters.
//! - [`battery`]: `/sys/class/power_supply`: wear (design against full charge, cycles) and charge or
//!   discharge rate now.
//! - [`net`]: `/proc/net/dev` byte counters.
//! - [`pci`]: the NVIDIA GPU's PCI device and whether it's asleep (runtime power management).
//! - [`nvme`]: the NVMe SMART / health log, parsed (pure) and read with the one read-only admin command
//!   (Get Log Page) on Linux.
//! - [`journal`]: kernel errors, crashes and unexpected shutdowns from the systemd journal.
//!
//! Sources: <https://docs.kernel.org/hwmon/sysfs-interface.html>, <https://docs.kernel.org/power/powercap/powercap.html>,
//! <https://docs.kernel.org/admin-guide/pm/cpufreq.html>, <https://www.kernel.org/doc/Documentation/ABI/testing/sysfs-class-power>,
//! NVM Express Base Specification 2.0, "SMART / Health Information (Log Page Identifier 02h)".

pub mod battery;
pub mod cpu;
pub mod hwmon;
pub mod journal;
pub mod net;
pub mod nvme;
pub mod pci;
pub mod rapl;
pub mod tree;

use std::fs;
use std::path::{Path, PathBuf};

/// A file's text, trimmed; `None` when it can't be read.
pub fn read_trim(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// A file holding one integer.
pub fn read_num(p: &Path) -> Option<i64> {
    read_trim(p)?.parse().ok()
}

/// Why a file couldn't be read, in words ("needs root" for a permission error).
pub fn read_err(p: &Path) -> Result<String, String> {
    fs::read_to_string(p).map(|s| s.trim().to_string()).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => format!("{} needs root to read", p.display()),
        _ => format!("{}: {e}", p.display()),
    })
}

/// The entries of `dir`, sorted by name (sysfs lists them in creation order).
pub fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort_by(|a, b| natural(a, b));
    v
}

/// Orders `cpu2` before `cpu10` and `hwmon3` before `hwmon12`.
fn natural(a: &Path, b: &Path) -> std::cmp::Ordering {
    let key = |p: &Path| {
        let s = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let digits = s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let (stem, num) = s.split_at(s.len() - digits);
        (stem.to_string(), num.parse::<u64>().unwrap_or(0), s.clone())
    };
    key(a).cmp(&key(b))
}

/// The directory under `class` whose `name` file reads `name`.
pub fn find_named(class: &Path, name: &str) -> Option<PathBuf> {
    entries(class).into_iter().find(|d| read_trim(&d.join("name")).as_deref() == Some(name))
}

/// A kernel CPU list ("0-3,8,10-11") as numbers.
pub fn cpu_list(s: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in s.trim().split(',').filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                    out.extend(a..=b);
                }
            }
            None => out.extend(part.trim().parse::<u32>().ok()),
        }
    }
    out
}

/// Whether this process may write `p` (opened for writing, nothing written: harmless on sysfs attributes).
pub fn writable(p: &Path) -> bool {
    fs::OpenOptions::new().write(true).open(p).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_lists_and_natural_order() {
        assert_eq!(cpu_list("0-3,8,10-11\n"), vec![0, 1, 2, 3, 8, 10, 11]);
        assert_eq!(cpu_list(""), Vec::<u32>::new());
        let t = tree::Tree::from_text("== a/cpu10/x\n1\n== a/cpu2/x\n1\n== a/cpu1/x\n1\n");
        let names: Vec<String> = entries(&t.path("a")).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["cpu1", "cpu2", "cpu10"]);
    }
}
