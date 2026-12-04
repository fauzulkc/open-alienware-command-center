//! Crashes, hardware errors and unexpected shutdowns from the systemd journal: what Windows' System log gives
//! the Windows build (WHEA-Logger, BugCheck 1001, Kernel-Power 41). Read-only: `journalctl` reads, nothing is
//! written or rotated.
//!
//! - **Hardware errors**: kernel messages for machine checks (`mce: [Hardware Error]: Machine check events
//!   logged`), PCIe AER reports (`AER: Corrected error received` / `Uncorrected ...`, `AER: ... error message
//!   received`) and EDAC memory errors (`EDAC ... CE` / `UE`).
//! - **Crashes**: kernel oopses, BUGs, general protection faults, soft and hard lockups, panics that reached
//!   the journal, and crash records systemd-pstore kept in `/var/lib/systemd/pstore` (a panic usually can't be
//!   written to the journal itself).
//! - **Unexpected shutdowns**: earlier boots in the window that never logged systemd's shutdown message
//!   (`MESSAGE_ID=98268866d1d54a499c4e98921d93bc40`, "System is powering down / rebooting"): power lost, a
//!   hang, a forced power-off.
//!
//! Without the `systemd-journal` (or `adm`) group a user sees only their own messages; that is said, not
//! counted as zero.

#[cfg(target_os = "linux")]
use crate::health::Events;
use serde_json::Value;
use std::collections::BTreeSet;

/// systemd's `SD_MESSAGE_SHUTDOWN`.
pub const SHUTDOWN_MESSAGE_ID: &str = "98268866d1d54a499c4e98921d93bc40";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    HardwareError,
    Crash,
}

/// What a kernel log line reports, if it's one of the counted kinds.
pub fn classify(line: &str) -> Option<Kind> {
    let l = line.trim();
    let hw = (l.contains("[Hardware Error]") && l.contains("Machine check events logged"))
        || (l.contains("AER:") && (l.contains("error received") || l.contains("error message received")))
        || (l.contains("EDAC") && (l.contains(" CE ") || l.contains(" UE ") || l.contains("CE memory") || l.contains("UE memory")));
    if hw {
        return Some(Kind::HardwareError);
    }
    let crash = ["Oops:", "kernel BUG at", "BUG: unable to handle", "general protection fault", "Kernel panic - not syncing", "watchdog: BUG: soft lockup", "Watchdog detected hard LOCKUP"];
    crash.iter().any(|c| l.contains(c)).then_some(Kind::Crash)
}

/// (hardware errors, crashes) in kernel log text (`journalctl -k -o cat`).
pub fn count_kernel(text: &str) -> (u64, u64) {
    text.lines().fold((0, 0), |(h, c), l| match classify(l) {
        Some(Kind::HardwareError) => (h + 1, c),
        Some(Kind::Crash) => (h, c + 1),
        None => (h, c),
    })
}

/// Earlier boots (not `current`) that started at or after `since_us` and never logged a shutdown:
/// `boots` is `journalctl --list-boots -o json`, `shutdowns` the boot ids that logged
/// [`SHUTDOWN_MESSAGE_ID`].
pub fn unexpected(boots: &str, shutdowns: &BTreeSet<String>, since_us: u64, current: &str) -> Result<u64, String> {
    let v: Value = serde_json::from_str(boots.trim()).map_err(|e| format!("the boot list isn't JSON ({e}); systemd 251 or later lists boots as JSON"))?;
    let list = v.as_array().ok_or("the boot list isn't a list")?;
    Ok(list
        .iter()
        .filter(|b| b["boot_id"].as_str().is_some_and(|id| id != current && !shutdowns.contains(id)))
        .filter(|b| b["first_entry"].as_u64().is_some_and(|t| t >= since_us))
        .count() as u64)
}

/// Boot ids from `journalctl ... -o json --output-fields=_BOOT_ID` lines.
pub fn boot_ids(json_lines: &str) -> BTreeSet<String> {
    json_lines.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()?["_BOOT_ID"].as_str().map(str::to_string)).collect()
}

/// Whether `journalctl`'s stderr says it can't see the system journal.
pub fn limited(stderr: &str) -> bool {
    stderr.contains("insufficient permissions") || stderr.contains("not seeing messages from other users and the system")
}

/// The last `days` days of the system journal (and systemd-pstore's crash records).
#[cfg(target_os = "linux")]
pub fn read(days: u32) -> Result<Events, String> {
    use std::process::Command;
    let run = |args: &[&str]| -> Result<(String, String), String> {
        let out = Command::new("journalctl").args(args).env("SYSTEMD_COLORS", "0").output().map_err(|e| format!("journalctl: {e} (no systemd journal on this system?)"))?;
        Ok((String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned()))
    };
    let since = format!("--since=-{days}d");
    let (kernel, err) = run(&["-k", "-q", "--no-pager", "-p", "4", "-o", "cat", &since])?;
    if limited(&err) {
        return Err("the system journal isn't readable by this user: join the systemd-journal (or adm) group, or run as root".into());
    }
    let (hardware_errors, mut crashes) = count_kernel(&kernel);
    let since_us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0).saturating_sub(days as u64 * 86_400_000_000);
    // systemd-pstore: one directory (or file) per crash record kept from firmware storage.
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(days as u64 * 86_400);
    crashes += std::fs::read_dir("/var/lib/systemd/pstore").into_iter().flatten().flatten().filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= cutoff)).count() as u64;
    let current = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().replace('-', "")).unwrap_or_default();
    let (boots, _) = run(&["--list-boots", "-o", "json", "-q", "--no-pager"])?;
    let (shut, _) = run(&["-q", "--no-pager", &since, "-o", "json", "--output-fields=_BOOT_ID", &format!("MESSAGE_ID={SHUTDOWN_MESSAGE_ID}")])?;
    let unexpected_shutdowns = unexpected(&boots, &boot_ids(&shut), since_us, &current)?;
    Ok(Events { days, hardware_errors, crashes, unexpected_shutdowns, system: "linux".into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kernel lines of the kinds counted, and look-alikes that aren't (written from the kernel's own message
    /// formats in arch/x86/kernel/cpu/mce, drivers/pci/pcie/aer.c, drivers/edac and kernel/panic.c).
    const KERNEL: &str = "\
mce: [Hardware Error]: Machine check events logged
mce: [Hardware Error]: CPU 3: Machine Check: 0 Bank 1: 9000004000010005
pcieport 0000:00:1c.0: AER: Corrected error message received from 0000:3b:00.0
pcieport 0000:00:1c.0: PCIe Bus Error: severity=Corrected, type=Physical Layer, (Receiver ID)
EDAC MC0: 1 CE memory read error on CPU_SrcID#0_Ha#0_Chan#1_DIMM#0
BUG: unable to handle page fault for address: ffffb8a2c0b5f000
Oops: 0000 [#1] PREEMPT SMP NOPTI
watchdog: BUG: soft lockup - CPU#2 stuck for 23s! [kworker/2:1:123]
nvidia: loading out-of-tree module taints kernel.
ACPI BIOS Error (bug): Could not resolve symbol [\\_SB.PC00.LPCB.EC0], AE_NOT_FOUND
";

    #[test]
    fn kernel_lines_are_counted_by_kind() {
        assert_eq!(count_kernel(KERNEL), (3, 3), "one MCE batch, one AER report, one EDAC CE; an unhandled fault, its oops, a lockup");
        assert_eq!(classify("ACPI BIOS Error (bug): Could not resolve symbol"), None, "firmware noise isn't a hardware error");
    }

    #[test]
    fn earlier_boots_without_a_shutdown_are_unexpected() {
        // `journalctl --list-boots -o json`, systemd 259's shape (ids shortened).
        let boots = r#"[{"index":-2,"boot_id":"aa","first_entry":1000,"last_entry":2000},{"index":-1,"boot_id":"bb","first_entry":3000,"last_entry":4000},{"index":0,"boot_id":"cc","first_entry":5000,"last_entry":6000}]"#;
        let shut = boot_ids("{\"_BOOT_ID\":\"aa\",\"__CURSOR\":\"x\"}\n");
        assert_eq!(unexpected(boots, &shut, 0, "cc").unwrap(), 1, "bb ended without a shutdown; cc is this boot");
        assert_eq!(unexpected(boots, &shut, 2_500, "cc").unwrap(), 1);
        assert_eq!(unexpected(boots, &shut, 3_500, "cc").unwrap(), 0, "bb started before the window");
        assert!(unexpected("IDX BOOT ID", &shut, 0, "cc").unwrap_err().contains("JSON"));
        assert!(limited("Hint: You are currently not seeing messages from other users and the system.\n"));
    }
}
