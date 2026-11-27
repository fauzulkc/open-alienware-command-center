//! The firmware the app reads and changes directly, per system. Every write keeps the gates of
//! `wiregent_hw::control` (verified model and BIOS, only modes and fans the machine reported, boost 0..=100,
//! the person's rate limit, a read-back):
//!
//! - Windows: AWCC's WMI interface, opened per change (this process must be elevated). The hardware service,
//!   when it runs, is used instead by the callers.
//! - Linux: the kernel's alienware-wmi driver through sysfs (`wiregent_hw::linux::LinuxSysfs`), one instance
//!   for readings and changes, so its fault rules and rate limit see everything. Changes need write access to
//!   the profile and boost files (root, or `packaging/linux/70-alien-cockpit.rules` and its group).

use cockpit_core::Modes;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;
use wiregent_oem_alienware::rules::Emergency;

/// "windows" or "linux", for the window's words.
pub const NAME: &str = if cfg!(windows) { "windows" } else { "linux" };

fn now_ms(modes: &Mutex<Modes>) -> u64 {
    let mut m = modes.lock().unwrap();
    m.started.get_or_insert_with(Instant::now).elapsed().as_millis() as u64
}

#[cfg(windows)]
mod sys {
    use super::*;
    use wiregent_hw::control::{apply_emergency, reset_fans, set_fan_boost, set_profile, this_machine_verified};

    fn open() -> Result<(wiregent_hw::wmi::Awcc, wiregent_oem_alienware::Discovery), String> {
        let fw = wiregent_hw::wmi::Awcc::open().map_err(|e| format!("{e:#}"))?;
        let d = wiregent_oem_alienware::Discovery::run(|c| wiregent_hw::Firmware::read(&fw, c).ok()).map_err(|e| e.to_string())?;
        Ok((fw, d))
    }

    pub fn route() -> Result<&'static str, String> {
        cockpit_core::route_for(wiregent_hw::client::service_present(), wiregent_hw::is_admin())
    }

    pub fn set_mode(modes: &Mutex<Modes>, profile: u8) -> Result<Value, String> {
        let (fw, d) = open()?;
        let t = now_ms(modes);
        let mut m = modes.lock().unwrap();
        let r = set_profile(&fw, &d, profile, this_machine_verified(), &mut m.limit, t, &std::thread::sleep).map_err(|e| format!("{e:#}"))?;
        Ok(serde_json::to_value(r).unwrap_or_default())
    }

    pub fn set_boost(modes: &Mutex<Modes>, fan: u8, level: u8) -> Result<Value, String> {
        let (fw, d) = open()?;
        let t = now_ms(modes);
        let mut m = modes.lock().unwrap();
        Ok(serde_json::to_value(set_fan_boost(&fw, &d, fan, level, this_machine_verified(), &mut m.limit, t, &std::thread::sleep).map_err(|e| format!("{e:#}"))?).unwrap_or_default())
    }

    pub fn reset() -> Vec<String> {
        match open() {
            Ok((fw, d)) => reset_fans(&fw, &d),
            Err(e) => vec![e],
        }
    }

    pub fn emergency(e: Emergency, person: &BTreeMap<u8, u8>) -> Vec<String> {
        match open() {
            Ok((fw, d)) => apply_emergency(&fw, &d, e, person, this_machine_verified()),
            Err(err) => vec![err],
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;
    use wiregent_hw::linux::LinuxSysfs;
    use wiregent_hw::machine::Machine;

    static MACHINE: Mutex<Option<LinuxSysfs>> = Mutex::new(None);

    /// Runs `f` on the one LinuxSysfs, opening it the first time (and again after a failure).
    pub fn with<T>(f: impl FnOnce(&mut LinuxSysfs) -> T) -> Result<T, String> {
        let mut g = MACHINE.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            *g = Some(LinuxSysfs::open_default().map_err(|e| format!("{e:#}"))?);
        }
        Ok(f(g.as_mut().expect("opened above")))
    }

    pub fn route() -> Result<&'static str, String> {
        let s = with(|m| m.support())?;
        if let (Err(modes), Err(_)) = (&s.modes, &s.boost) {
            return Err(modes.clone());
        }
        s.writable.map(|_| "direct")
    }

    pub fn set_mode(modes: &Mutex<Modes>, profile: u8) -> Result<Value, String> {
        let t = now_ms(modes);
        let r = with(|m| m.set_profile(profile, t))?.map_err(|e| format!("{e:#}"))?;
        Ok(serde_json::to_value(r).unwrap_or_default())
    }

    pub fn set_boost(modes: &Mutex<Modes>, fan: u8, level: u8) -> Result<Value, String> {
        let t = now_ms(modes);
        let r = with(|m| m.set_fan_boost(fan, level, t))?.map_err(|e| format!("{e:#}"))?;
        Ok(serde_json::to_value(r).unwrap_or_default())
    }

    pub fn reset() -> Vec<String> {
        with(|m| m.reset_fans()).unwrap_or_else(|e| vec![e])
    }

    pub fn emergency(e: Emergency, person: &BTreeMap<u8, u8>) -> Vec<String> {
        with(|m| m.apply_emergency(e, person)).unwrap_or_else(|err| vec![err])
    }

    /// One reading and the lists, as the service would send them.
    pub fn reading(t_ms: u64) -> Result<(Value, Value), String> {
        with(|m| (serde_json::to_value(m.snapshot(t_ms)).unwrap_or_default(), serde_json::to_value(m.discovery().lists()).unwrap_or_default()))
    }

    /// After a sleep: the fault rules start over.
    pub fn resumed() {
        let _ = with(|m| m.resumed());
    }
}

/// Whether a mode or fan change could go through now, and how ("service" or "direct"), or why not.
pub fn mode_route() -> Result<&'static str, String> {
    sys::route()
}

/// A mode switch on this process's own connection to the firmware.
pub fn direct_set_mode(modes: &Mutex<Modes>, profile: u8) -> Result<Value, String> {
    sys::set_mode(modes, profile)
}

/// A fan's boost on this process's own connection.
pub fn direct_set_boost(modes: &Mutex<Modes>, fan: u8, level: u8) -> Result<Value, String> {
    sys::set_boost(modes, fan, level)
}

/// Every fan back on the firmware's curve; errors collected.
pub fn direct_reset_fans() -> Vec<String> {
    sys::reset()
}

/// An emergency rule decision carried out; errors collected.
pub fn direct_emergency(e: Emergency, person: &BTreeMap<u8, u8>) -> Vec<String> {
    sys::emergency(e, person)
}

#[cfg(not(windows))]
pub use sys::{reading as linux_reading, resumed as linux_resumed};
