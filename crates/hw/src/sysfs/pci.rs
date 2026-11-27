//! The NVIDIA GPU's PCI device and its runtime power state. A laptop's NVIDIA GPU sleeps (runtime
//! `suspended`) when nothing uses it; asking NVML anything wakes it and costs battery, so background readers
//! leave it alone while it sleeps and say so.

use super::{entries, read_trim};
use std::path::{Path, PathBuf};

pub const NVIDIA: &str = "0x10de";

/// The first NVIDIA display controller (PCI class 0x03xxxx) under `root`.
pub fn nvidia_gpu(root: &Path) -> Option<PathBuf> {
    entries(&root.join("sys/bus/pci/devices")).into_iter().find(|d| read_trim(&d.join("vendor")).as_deref() == Some(NVIDIA) && read_trim(&d.join("class")).is_some_and(|c| c.starts_with("0x03")))
}

/// Whether the NVIDIA GPU is asleep (runtime power management): `Some(true)` asleep, `Some(false)` awake,
/// `None` when there is no NVIDIA GPU or it doesn't say.
pub fn nvidia_asleep(root: &Path) -> Option<bool> {
    let d = nvidia_gpu(root)?;
    read_trim(&d.join("power/runtime_status")).map(|s| s == "suspended" || s == "suspending")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    #[test]
    fn the_x17s_gpu_and_its_sleep() {
        let t = Tree::from_text(fixtures::X17_R2);
        assert_eq!(read_trim(&nvidia_gpu(t.root()).unwrap().join("device")).as_deref(), Some("0x24dc"), "the GPU, not the Intel GPU at 00:02.0 nor the audio function");
        assert_eq!(nvidia_asleep(t.root()), Some(true));
        t.put("sys/bus/pci/devices/0000:01:00.0/power/runtime_status", "active");
        assert_eq!(nvidia_asleep(t.root()), Some(false));
        assert_eq!(nvidia_asleep(Tree::new().root()), None);
    }
}
