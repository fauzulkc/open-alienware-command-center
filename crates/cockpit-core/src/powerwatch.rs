//! Power changes on Linux, for the keyboard's power rules: what Windows' power broadcasts give the Windows
//! build (`lightctl::PowerEvent`). Polled every couple of seconds from plain files, no daemon to talk to:
//!
//! - **Resume**: the monotonic clock stops while the laptop sleeps and the boot-time clock doesn't, so a jump
//!   between them is a sleep that ended. (A suspend can't be seen coming this way: the firmware turns the
//!   keyboard's lights off for the sleep itself, and on resume the look is written again.)
//! - **Lid**: `/proc/acpi/button/lid/*/state` ("open" / "closed").
//! - **Display**: the built-in panel's DRM connector (`/sys/class/drm/card*-eDP-*/dpms`, "On" / "Off").

use crate::lightctl::PowerEvent;
use std::path::Path;

/// A gap this long between the boot-time and monotonic clocks is a sleep.
pub const SLEEP_GAP_MS: u64 = 3_000;

#[derive(Debug, Default)]
pub struct PowerWatch {
    lid_open: Option<bool>,
    display_on: Option<bool>,
    gap_ms: Option<u64>,
}

/// The lid: `Some(true)` open, `Some(false)` closed, `None` no lid switch.
pub fn lid_open(root: &Path) -> Option<bool> {
    let dir = root.join("proc/acpi/button/lid");
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let s = std::fs::read_to_string(e.path().join("state")).ok()?;
        let v = s.split(':').nth(1)?.trim().to_string();
        Some(v == "open")
    })
}

/// The built-in panel: `Some(true)` on, `Some(false)` off, `None` when there's no eDP / LVDS connector.
pub fn panel_on(root: &Path) -> Option<bool> {
    let mut v: Vec<_> = std::fs::read_dir(root.join("sys/class/drm")).ok()?.flatten().filter(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        n.contains("-eDP-") || n.contains("-LVDS-")
    }).collect();
    v.sort_by_key(|e| e.file_name());
    v.iter().find_map(|e| std::fs::read_to_string(e.path().join("dpms")).ok().map(|s| s.trim() == "On"))
}

impl PowerWatch {
    /// The changes since the last call. `boot_ms` and `mono_ms` are the boot-time and monotonic clocks now
    /// (any origin; only their difference counts). The first call sets the baseline and reports nothing.
    pub fn poll(&mut self, root: &Path, boot_ms: u64, mono_ms: u64) -> Vec<PowerEvent> {
        let mut out = Vec::new();
        let gap = boot_ms.saturating_sub(mono_ms);
        if let Some(before) = self.gap_ms {
            if gap.saturating_sub(before) >= SLEEP_GAP_MS {
                out.push(PowerEvent::Resume);
            }
        }
        self.gap_ms = Some(gap);
        let lid = lid_open(root);
        if let (Some(before), Some(now)) = (self.lid_open, lid) {
            if before != now {
                out.push(PowerEvent::Lid { open: now });
            }
        }
        self.lid_open = lid.or(self.lid_open);
        let panel = panel_on(root);
        if let (Some(before), Some(now)) = (self.display_on, panel) {
            if before != now {
                out.push(PowerEvent::Display { on: now });
            }
        }
        self.display_on = panel.or(self.display_on);
        out
    }
}

/// The boot-time and monotonic clocks now, ms.
#[cfg(target_os = "linux")]
pub fn clocks_ms() -> (u64, u64) {
    let read = |id| {
        // SAFETY: `t` is a plain timespec filled by clock_gettime.
        let mut t: libc::timespec = unsafe { std::mem::zeroed() };
        unsafe { libc::clock_gettime(id, &mut t) };
        t.tv_sec as u64 * 1_000 + t.tv_nsec as u64 / 1_000_000
    };
    (read(libc::CLOCK_BOOTTIME), read(libc::CLOCK_MONOTONIC))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiregent_hw::sysfs::tree::Tree;

    #[test]
    fn resume_lid_and_panel_changes() {
        let t = Tree::from_text("== proc/acpi/button/lid/LID0/state\nstate:      open\n== sys/class/drm/card1-eDP-1/dpms\nOn\n== sys/class/drm/card1-HDMI-A-1/dpms\nOff\n");
        let mut w = PowerWatch::default();
        assert!(w.poll(t.root(), 10_000, 9_000).is_empty(), "the baseline");
        assert!(w.poll(t.root(), 12_000, 11_000).is_empty(), "both clocks moved together: awake");
        assert_eq!(w.poll(t.root(), 80_000, 13_000), vec![PowerEvent::Resume], "the boot clock ran on while asleep");
        t.put("proc/acpi/button/lid/LID0/state", "state:      closed\n");
        t.put("sys/class/drm/card1-eDP-1/dpms", "Off\n");
        assert_eq!(w.poll(t.root(), 82_000, 15_000), vec![PowerEvent::Lid { open: false }, PowerEvent::Display { on: false }]);
        assert!(w.poll(t.root(), 84_000, 17_000).is_empty(), "no change, no event");
        assert_eq!((lid_open(Tree::new().root()), panel_on(Tree::new().root())), (None, None));
    }
}
