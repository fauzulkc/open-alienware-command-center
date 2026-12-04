//! The lighting devices on Linux: every hidraw node (`/sys/class/hidraw/hidrawN`), its USB ids from
//! `device/uevent` (`HID_ID=0003:00000D62:0000CABC`) and its collections from `device/report_descriptor`
//! ([`crate::hiddesc`]), classified by alien-tools' rules ([`crate::classify`]) as on Windows.
//!
//! Read-only: only sysfs files are read here; no device node is opened. Like the Windows probe, only nodes of
//! the AlienFX vendors (187C, 0D62) are looked at further. Writing goes through `device::HidrawDevice`.
//!
//! Without root, the `/dev/hidrawN` nodes are root's; `packaging/linux/70-alien-cockpit.rules` gives the
//! signed-in user access to these two devices only (`TAG+="uaccess"`).
#![forbid(unsafe_code)]

use crate::detect::{classify, ApiVersion, VID_ALIENWARE, VID_DARFON};
use crate::hiddesc::{parse, Collection};
use std::path::{Path, PathBuf};

/// One hidraw node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidrawInterface {
    /// The device node (`/dev/hidrawN`, under the root).
    pub node: PathBuf,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    /// The USB interface number (`HID_PHYS` ends in `/inputN`).
    pub interface: Option<u8>,
    pub collections: Vec<Collection>,
    /// The first collection alien-tools would drive, and its report length.
    pub api: Option<ApiVersion>,
    pub report_len: Option<u16>,
    pub error: Option<String>,
}

/// `HID_ID=bus:vendor:product` (hex, 4 and 8 digits) as (vid, pid).
pub fn hid_id(uevent: &str) -> Option<(u16, u16)> {
    let v = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = v.trim().split(':');
    let _bus = parts.next()?;
    let vid = u32::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((vid as u16, pid as u16))
}

fn field<'a>(uevent: &'a str, key: &str) -> Option<&'a str> {
    uevent.lines().find_map(|l| l.strip_prefix(key)).map(str::trim)
}

/// Every hidraw node of the AlienFX vendors under `root`, in node order.
pub fn enumerate(root: &Path) -> Vec<HidrawInterface> {
    let class = root.join("sys/class/hidraw");
    let mut nodes: Vec<(u32, PathBuf)> = std::fs::read_dir(&class).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("hidraw")?.parse().ok()?, e.path()))).collect();
    nodes.sort();
    let mut out = Vec::new();
    for (n, dir) in nodes {
        let Ok(uevent) = std::fs::read_to_string(dir.join("device/uevent")) else { continue };
        let Some((vid, pid)) = hid_id(&uevent) else { continue };
        if vid != VID_ALIENWARE && vid != VID_DARFON {
            continue;
        }
        let interface = field(&uevent, "HID_PHYS=").and_then(|p| p.rsplit_once("/input")).and_then(|(_, i)| i.parse().ok());
        let mut iface = HidrawInterface { node: root.join(format!("dev/hidraw{n}")), vid, pid, name: field(&uevent, "HID_NAME=").unwrap_or_default().to_string(), interface, collections: Vec::new(), api: None, report_len: None, error: None };
        match std::fs::read(dir.join("device/report_descriptor")).map_err(|e| e.to_string()).and_then(|d| parse(&d)) {
            Ok(cols) => {
                if let Some(d) = cols.iter().find_map(|c| classify(vid, pid, c.usage, c.output_len, c.feature_len)) {
                    iface.api = Some(d.version);
                    iface.report_len = Some(d.report_len);
                }
                iface.collections = cols;
            }
            Err(e) => iface.error = Some(format!("report descriptor: {e}")),
        }
        out.push(iface);
    }
    out
}

/// `_IOC(_IOC_READ | _IOC_WRITE, 'H', nr, len)` (linux/hidraw.h).
pub const fn ioc_rw(nr: u64, len: usize) -> u64 {
    (3 << 30) | ((len as u64 & 0x3FFF) << 16) | ((b'H' as u64) << 8) | nr
}

/// `HIDIOCSFEATURE(len)`: send a feature report (v5 writes).
pub const fn hidiocsfeature(len: usize) -> u64 {
    ioc_rw(0x06, len)
}

/// `HIDIOCGFEATURE(len)`: read a feature report (v5 status).
pub const fn hidiocgfeature(len: usize) -> u64 {
    ioc_rw(0x07, len)
}

/// `HIDIOCGINPUT(len)`: read an input report on request (v4 status; Linux 5.11+).
pub const fn hidiocginput(len: usize) -> u64 {
    ioc_rw(0x0A, len)
}

/// The first node that speaks `api`.
pub fn find(root: &Path, api: ApiVersion) -> Option<HidrawInterface> {
    enumerate(root).into_iter().find(|i| i.api == Some(api) && i.error.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiregent_hw::sysfs::tree::{fixtures, Tree};

    #[test]
    fn the_x17s_keyboard_and_zone_controller_are_found() {
        let t = Tree::from_text(fixtures::X17_R2);
        let all = enumerate(t.root());
        assert_eq!(all.len(), 2, "the touchpad (04F3) isn't looked at");
        let kb = find(t.root(), ApiVersion::V5).unwrap();
        assert_eq!((kb.vid, kb.pid, kb.interface, kb.report_len), (0x0D62, 0xCABC, Some(2), Some(64)));
        assert!(kb.node.ends_with("dev/hidraw1"));
        let z = find(t.root(), ApiVersion::V4).unwrap();
        assert_eq!((z.vid, z.pid, z.report_len), (0x187C, 0x0550, Some(34)));
        assert!(z.node.ends_with("dev/hidraw2"));
    }

    #[test]
    fn ioctl_numbers_match_the_kernel_headers() {
        // From linux/hidraw.h on x86-64: HIDIOCSFEATURE(64) = 0xC0404806, HIDIOCGFEATURE(64) = 0xC0404807,
        // HIDIOCGINPUT(34) = 0xC022480A.
        assert_eq!(hidiocsfeature(64), 0xC040_4806);
        assert_eq!(hidiocgfeature(64), 0xC040_4807);
        assert_eq!(hidiocginput(34), 0xC022_480A);
    }

    #[test]
    fn ids_from_uevent() {
        assert_eq!(hid_id("DRIVER=hid-generic\nHID_ID=0003:00000D62:0000CABC\n"), Some((0x0D62, 0xCABC)));
        assert_eq!(hid_id("HID_NAME=x\n"), None);
    }
}
