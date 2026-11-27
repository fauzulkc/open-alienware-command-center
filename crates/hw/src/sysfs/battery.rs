//! The battery and the adapter from `/sys/class/power_supply`: wear (design against full-charge capacity,
//! cycles) for health, and the charge or discharge rate now for the power picture.
//!
//! Capacities come as energy (`energy_full_design`, µWh) or, on some batteries, as charge (`charge_*`, µAh,
//! turned into energy at `voltage_min_design`). The rate is `power_now` (µW) or `current_now` x
//! `voltage_now`.

use super::{entries, read_num, read_trim};
use crate::clocks::BatteryNow;
use crate::health::{battery, Battery};
use std::path::{Path, PathBuf};

fn supplies(root: &Path, kind: &str) -> Vec<PathBuf> {
    entries(&root.join("sys/class/power_supply")).into_iter().filter(|d| read_trim(&d.join("type")).as_deref() == Some(kind)).collect()
}

/// The first battery that's present.
pub fn battery_dir(root: &Path) -> Option<PathBuf> {
    supplies(root, "Battery").into_iter().find(|d| read_num(&d.join("present")) != Some(0) && read_trim(&d.join("scope")).as_deref() != Some("Device"))
}

fn pos(p: &Path) -> Option<u64> {
    read_num(p).filter(|v| *v > 0).map(|v| v as u64)
}

/// Battery wear: design and full-charge capacity in mWh, and the cycle count when the battery reports one.
pub fn wear(root: &Path) -> Result<Battery, String> {
    let d = battery_dir(root).ok_or("no battery in /sys/class/power_supply")?;
    let (design, full) = match (pos(&d.join("energy_full_design")), pos(&d.join("energy_full"))) {
        (Some(a), Some(b)) => (a / 1_000, b / 1_000),
        _ => {
            let v = pos(&d.join("voltage_min_design")).or_else(|| pos(&d.join("voltage_now"))).ok_or("the battery reports neither energy nor a voltage for its charge")?;
            let mwh = |uah: u64| (uah as u128 * v as u128 / 1_000_000_000) as u64;
            match (pos(&d.join("charge_full_design")), pos(&d.join("charge_full"))) {
                (Some(a), Some(b)) => (mwh(a), mwh(b)),
                _ => return Err("the battery didn't report its capacities".into()),
            }
        }
    };
    let cycles = read_num(&d.join("cycle_count")).filter(|c| *c > 0).map(|c| c as u32);
    battery(design as u32, full as u32, cycles).ok_or_else(|| format!("the battery's capacities don't make sense ({design} mWh design, {full} mWh full)"))
}

/// On AC or battery, and how fast the battery charges or discharges now (W).
pub fn now(root: &Path) -> Option<BatteryNow> {
    let mains = supplies(root, "Mains");
    let ac_online = mains.iter().any(|d| read_num(&d.join("online")) == Some(1));
    let Some(d) = battery_dir(root) else {
        return (!mains.is_empty()).then_some(BatteryNow { on_ac: ac_online, charging_w: 0.0, discharging_w: 0.0 });
    };
    let status = read_trim(&d.join("status")).unwrap_or_default();
    let watts = match read_num(&d.join("power_now")) {
        Some(uw) => uw.unsigned_abs() as f64 / 1e6,
        None => match (read_num(&d.join("current_now")), read_num(&d.join("voltage_now"))) {
            (Some(ua), Some(uv)) => ua.unsigned_abs() as f64 * uv.unsigned_abs() as f64 / 1e12,
            _ => 0.0,
        },
    };
    let discharging = status == "Discharging";
    let on_ac = if mains.is_empty() { !discharging } else { ac_online };
    Some(BatteryNow { on_ac, charging_w: if status == "Charging" { watts } else { 0.0 }, discharging_w: if discharging { watts } else { 0.0 } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::tree::{fixtures, Tree};

    #[test]
    fn wear_and_rate_from_the_x17_tree() {
        let t = Tree::from_text(fixtures::X17_R2);
        let b = wear(t.root()).unwrap();
        assert_eq!((b.design_mwh, b.full_mwh, b.wear_pct, b.cycles), (87_000, 52_200, 40.0, Some(212)));
        let n = now(t.root()).unwrap();
        assert!(!n.on_ac && n.charging_w == 0.0 && (n.discharging_w - 38.5).abs() < 1e-9, "{n:?}");
        t.put("sys/class/power_supply/AC/online", "1");
        t.put("sys/class/power_supply/BAT0/status", "Charging");
        let n = now(t.root()).unwrap();
        assert!(n.on_ac && (n.charging_w - 38.5).abs() < 1e-9 && n.discharging_w == 0.0);
    }

    #[test]
    fn charge_based_batteries_and_none() {
        let t = Tree::from_text("== sys/class/power_supply/BAT1/type\nBattery\n== sys/class/power_supply/BAT1/present\n1\n== sys/class/power_supply/BAT1/charge_full_design\n5000000\n== sys/class/power_supply/BAT1/charge_full\n4500000\n== sys/class/power_supply/BAT1/voltage_min_design\n11400000\n== sys/class/power_supply/BAT1/status\nDischarging\n== sys/class/power_supply/BAT1/current_now\n2000000\n== sys/class/power_supply/BAT1/voltage_now\n12000000\n");
        let b = wear(t.root()).unwrap();
        assert_eq!((b.design_mwh, b.full_mwh, b.cycles), (57_000, 51_300, None));
        let n = now(t.root()).unwrap();
        assert!(!n.on_ac && (n.discharging_w - 24.0).abs() < 1e-9, "no adapter listed: discharging means on battery");
        assert!(wear(Tree::new().root()).unwrap_err().contains("no battery"));
        assert_eq!(now(Tree::new().root()), None);
    }
}
