//! Every hwmon device (`/sys/class/hwmon/hwmon*`), and the temperatures the laptop's own driver may not give:
//! the CPU package from `coretemp` (Intel, "Package id 0") or `k10temp` / `zenpower` (AMD, "Tctl" or
//! "Tdie"), a Radeon or nouveau GPU. Values in millidegrees and RPM, as the hwmon ABI gives them.

use super::{entries, read_num, read_trim};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub n: u32,
    pub label: Option<String>,
    /// The `*_input` file.
    pub input: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub dir: PathBuf,
    pub temps: Vec<Channel>,
    pub fans: Vec<Channel>,
}

/// Every `<prefix>N_input` channel of `dir`, ascending, with its label.
pub fn channels(dir: &Path, prefix: &str) -> Vec<Channel> {
    let mut ns: Vec<u32> = entries(dir)
        .iter()
        .filter_map(|p| p.file_name()?.to_str()?.strip_prefix(prefix)?.strip_suffix("_input")?.parse().ok())
        .filter(|n| *n > 0)
        .collect();
    ns.sort_unstable();
    ns.dedup();
    ns.into_iter().map(|n| Channel { n, label: read_trim(&dir.join(format!("{prefix}{n}_label"))), input: dir.join(format!("{prefix}{n}_input")) }).collect()
}

/// Every hwmon device under `root`.
pub fn devices(root: &Path) -> Vec<Device> {
    entries(&root.join("sys/class/hwmon"))
        .into_iter()
        .filter_map(|dir| {
            let name = read_trim(&dir.join("name"))?;
            Some(Device { name, temps: channels(&dir, "temp"), fans: channels(&dir, "fan"), dir })
        })
        .collect()
}

/// Millidegrees to whole degrees (rounded); `None` for a negative or absurd value.
pub fn celsius(milli: i64) -> Option<i32> {
    (0..=150_000).contains(&milli).then(|| ((milli + 500) / 1000) as i32)
}

/// A channel's temperature now, °C.
pub fn read_celsius(input: &Path) -> Option<i32> {
    celsius(read_num(input)?)
}

/// The CPU package temperature channel: (driver, its `tempN_input`).
pub fn cpu_package(root: &Path) -> Option<(String, PathBuf)> {
    let devs = devices(root);
    let find = |driver: &str, labels: &[&str]| {
        devs.iter().filter(|d| d.name == driver).find_map(|d| d.temps.iter().find(|c| c.label.as_deref().is_some_and(|l| labels.contains(&l))).or(d.temps.first()).map(|c| (d.name.clone(), c.input.clone())))
    };
    find("coretemp", &["Package id 0"]).or_else(|| find("k10temp", &["Tctl", "Tdie"])).or_else(|| find("zenpower", &["Tdie", "Tctl"]))
}

/// A GPU temperature channel the kernel's own drivers give (amdgpu "edge", nouveau): (driver, input). The
/// NVIDIA driver has none; its temperature comes through NVML.
pub fn gpu(root: &Path) -> Option<(String, PathBuf)> {
    devices(root).into_iter().filter(|d| d.name == "amdgpu" || d.name == "nouveau").find_map(|d| {
        let c = d.temps.iter().find(|c| c.label.as_deref() == Some("edge")).or(d.temps.first())?;
        Some((d.name.clone(), c.input.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    #[test]
    fn the_x17_tree_has_its_devices_and_the_cpu_package() {
        let t = Tree::from_text(fixtures::X17_R2);
        let names: Vec<String> = devices(t.root()).into_iter().map(|d| d.name).collect();
        assert!(names.contains(&"alienware_wmi".to_string()) && names.contains(&"coretemp".to_string()), "{names:?}");
        let (driver, input) = cpu_package(t.root()).unwrap();
        assert_eq!(driver, "coretemp");
        assert_eq!(read_celsius(&input), Some(71), "Package id 0, not a core");
        assert_eq!(gpu(t.root()), None, "the NVIDIA driver has no hwmon");
    }

    #[test]
    fn amd_cpus_and_kernel_gpu_drivers() {
        let t = Tree::from_text("== sys/class/hwmon/hwmon0/name\nk10temp\n== sys/class/hwmon/hwmon0/temp1_label\nTctl\n== sys/class/hwmon/hwmon0/temp1_input\n65500\n== sys/class/hwmon/hwmon0/temp3_label\nTccd1\n== sys/class/hwmon/hwmon0/temp3_input\n60000\n== sys/class/hwmon/hwmon1/name\namdgpu\n== sys/class/hwmon/hwmon1/temp1_label\nedge\n== sys/class/hwmon/hwmon1/temp1_input\n48000\n");
        let (d, p) = cpu_package(t.root()).unwrap();
        assert_eq!((d.as_str(), read_celsius(&p)), ("k10temp", Some(66)));
        assert_eq!(gpu(t.root()).map(|(d, p)| (d, read_celsius(&p))), Some(("amdgpu".into(), Some(48))));
        assert_eq!(celsius(-1), None);
        assert_eq!(celsius(255_000), None, "a disconnected sensor's 255 °C");
    }
}
