//! NVMe drive health: the model from sysfs, the temperature from the drive's hwmon (any user), and wear from
//! the SMART / Health Information log (NVMe log page 02h), read with Get Log Page.
//!
//! Get Log Page is a read: it returns the drive's own counters and changes nothing. It is the only admin
//! command this module can send ([`GET_LOG_PAGE`], checked before the ioctl), and it needs root (the
//! `/dev/nvmeN` character device is root's), so as a normal user wear shows as "needs root" and the rest
//! still shows. No SMART self-test, no feature, no format, nothing else is ever sent.

use super::{entries, read_trim};
use crate::health::Disk;
use std::path::Path;

/// The SMART / Health Information log's length.
pub const SMART_LEN: usize = 512;
/// NVMe admin opcode Get Log Page.
pub const GET_LOG_PAGE: u8 = 0x02;
/// Log page identifier: SMART / Health Information.
pub const LOG_SMART: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Smart {
    pub critical_warning: u8,
    pub temp_c: Option<u32>,
    pub available_spare_pct: u8,
    pub percentage_used: u8,
    pub power_on_hours: u64,
    pub unsafe_shutdowns: u64,
    pub media_errors: u64,
}

fn le128(b: &[u8]) -> u64 {
    // The counters are 128-bit; anything past 64 bits would be centuries of use, so it saturates.
    let lo = u64::from_le_bytes(b[..8].try_into().unwrap());
    if b[8..16].iter().any(|x| *x != 0) {
        u64::MAX
    } else {
        lo
    }
}

/// The SMART / Health log's fields (NVMe Base Specification 2.0, Figure 207): byte 0 critical warning, 1-2
/// composite temperature in kelvin, 3 available spare, 5 percentage used, 128-143 power-on hours, 144-159
/// unsafe shutdowns, 160-175 media and data integrity errors.
pub fn parse_smart(b: &[u8]) -> Option<Smart> {
    if b.len() < SMART_LEN {
        return None;
    }
    let kelvin = u16::from_le_bytes([b[1], b[2]]) as u32;
    Some(Smart {
        critical_warning: b[0],
        temp_c: (kelvin > 273 && kelvin < 273 + 150).then(|| kelvin - 273),
        available_spare_pct: b[3],
        percentage_used: b[5],
        power_on_hours: le128(&b[128..144]),
        unsafe_shutdowns: le128(&b[144..160]),
        media_errors: le128(&b[160..176]),
    })
}

/// Every NVMe controller under `root` (`/sys/class/nvme/nvmeN`): its device name, model, hwmon temperature.
pub fn controllers(root: &Path) -> Vec<(String, String, Option<u32>)> {
    entries(&root.join("sys/class/nvme"))
        .into_iter()
        .filter_map(|d| {
            let name = d.file_name()?.to_string_lossy().into_owned();
            let model = read_trim(&d.join("model")).unwrap_or_else(|| name.clone());
            let temp = entries(&d).into_iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("hwmon"))).find_map(|h| super::hwmon::read_celsius(&h.join("temp1_input"))).map(|c| c as u32);
            Some((name, model, temp))
        })
        .collect()
}

/// The drives' health: model and temperature for every user; wear, hours and errors where `smart` can read
/// the log (`smart(name)`: `Err` says why not). Returns the disks and what couldn't be read.
pub fn disks(root: &Path, smart: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> (Vec<Disk>, Vec<String>) {
    let (mut out, mut missing) = (Vec::new(), Vec::new());
    for (name, model, temp) in controllers(root) {
        match smart(&name).and_then(|b| parse_smart(&b).ok_or_else(|| "the SMART log was short".to_string())) {
            Ok(s) => out.push(Disk { name: model, wear_pct: Some(s.percentage_used as u32), temp_c: s.temp_c.or(temp), read_errors: Some(s.media_errors), power_on_hours: Some(s.power_on_hours) }),
            Err(e) => {
                missing.push(format!("disk wear ({model}): {e}"));
                out.push(Disk { name: model, wear_pct: None, temp_c: temp, read_errors: None, power_on_hours: None });
            }
        }
    }
    (out, missing)
}

/// The SMART log of `/dev/<name>` through `NVME_IOCTL_ADMIN_CMD` (Get Log Page only).
#[cfg(target_os = "linux")]
pub fn read_smart(name: &str) -> Result<Vec<u8>, String> {
    use std::os::fd::AsRawFd;
    /// `struct nvme_admin_cmd` (linux/nvme_ioctl.h), 72 bytes.
    #[repr(C)]
    #[derive(Default)]
    struct AdminCmd {
        opcode: u8,
        flags: u8,
        rsvd1: u16,
        nsid: u32,
        cdw2: u32,
        cdw3: u32,
        metadata: u64,
        addr: u64,
        metadata_len: u32,
        data_len: u32,
        cdw10: u32,
        cdw11: u32,
        cdw12: u32,
        cdw13: u32,
        cdw14: u32,
        cdw15: u32,
        timeout_ms: u32,
        result: u32,
    }
    /// `_IOWR('N', 0x41, struct nvme_admin_cmd)`.
    const NVME_IOCTL_ADMIN_CMD: u64 = (3 << 30) | ((std::mem::size_of::<AdminCmd>() as u64) << 16) | ((b'N' as u64) << 8) | 0x41;
    if !name.starts_with("nvme") || name.contains('/') {
        return Err(format!("{name} isn't an NVMe controller"));
    }
    let f = std::fs::File::open(format!("/dev/{name}")).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "needs root (sudo cockpit health)".to_string(),
        _ => format!("/dev/{name}: {e}"),
    })?;
    let mut buf = vec![0u8; SMART_LEN];
    let numd = (SMART_LEN / 4 - 1) as u32;
    let cmd = AdminCmd { opcode: GET_LOG_PAGE, nsid: 0xFFFF_FFFF, addr: buf.as_mut_ptr() as u64, data_len: SMART_LEN as u32, cdw10: (numd << 16) | LOG_SMART as u32, timeout_ms: 2_000, ..Default::default() };
    // The one command this function sends: a read of the SMART log.
    assert_eq!(cmd.opcode, GET_LOG_PAGE);
    // SAFETY: a valid fd; `cmd` describes `buf`, which outlives the call and is SMART_LEN bytes.
    let r = unsafe { libc::ioctl(f.as_raw_fd(), NVME_IOCTL_ADMIN_CMD as _, &cmd as *const AdminCmd) };
    if r < 0 {
        let e = std::io::Error::last_os_error();
        return Err(if e.kind() == std::io::ErrorKind::PermissionDenied { "needs root (sudo cockpit health)".into() } else { format!("Get Log Page: {e}") });
    }
    if r > 0 {
        return Err(format!("the drive refused Get Log Page (status 0x{r:x})"));
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    /// A SMART log with the values the x17 tree's drive reports (built byte by byte from the spec's layout).
    fn smart_bytes() -> Vec<u8> {
        let mut b = vec![0u8; SMART_LEN];
        b[1..3].copy_from_slice(&(273u16 + 41).to_le_bytes());
        b[3] = 100;
        b[5] = 7;
        b[128..136].copy_from_slice(&3_210u64.to_le_bytes());
        b[144..152].copy_from_slice(&87u64.to_le_bytes());
        b
    }

    #[test]
    fn the_smart_log_is_read_by_the_spec() {
        let s = parse_smart(&smart_bytes()).unwrap();
        assert_eq!(s, Smart { critical_warning: 0, temp_c: Some(41), available_spare_pct: 100, percentage_used: 7, power_on_hours: 3_210, unsafe_shutdowns: 87, media_errors: 0 });
        assert_eq!(parse_smart(&[0u8; 100]), None);
        let mut b = smart_bytes();
        b[1..3].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(parse_smart(&b).unwrap().temp_c, None, "0 K: not reported");
    }

    #[test]
    fn disks_with_and_without_root() {
        let t = Tree::from_text(fixtures::X17_R2);
        let (d, missing) = disks(t.root(), &|_| Ok(smart_bytes()));
        assert_eq!(d, vec![Disk { name: "PM9A1 NVMe Samsung 1024GB".into(), wear_pct: Some(7), temp_c: Some(41), read_errors: Some(0), power_on_hours: Some(3_210) }]);
        assert!(missing.is_empty());
        let (d, missing) = disks(t.root(), &|_| Err("needs root (sudo cockpit health)".into()));
        assert_eq!((d[0].wear_pct, d[0].temp_c), (None, Some(38)), "the hwmon temperature still shows");
        assert_eq!(missing, vec!["disk wear (PM9A1 NVMe Samsung 1024GB): needs root (sudo cockpit health)".to_string()]);
    }
}
