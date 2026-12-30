//! The thermal mode at sign-in and after sleep. The firmware forgets the mode over a restart; AWCC sets its
//! own at sign-in, and without AWCC nothing did. Alien Cockpit started by its sign-in task sets the mode the
//! person last chose (or the one picked in Settings), and after sleep puts back the mode it slept in.
//!
//! While AWCC's own helper runs nothing is set: one program drives the modes (as with the boost key).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use wiregent_hw::control::parse_profile;
use wiregent_oem_alienware::GMODE;

/// `Settings::start_mode`: the mode last chosen, or leave the firmware's own; otherwise a mode id ("0xA1").
pub const LAST: &str = "last";
pub const KEEP: &str = "keep";

/// Whether a `startMode` value is one Settings takes: "last", "keep" or a resting mode's id. G-Mode isn't one,
/// as with `defaultProfile`: the laptop shouldn't start flat out.
pub fn valid(v: &str) -> bool {
    v == LAST || v == KEEP || (v != "0xAB" && crate::PROFILES.contains(&v))
}

/// The mode to set at sign-in, or None to leave it. `last` falls back to `default` when nothing was chosen yet.
pub fn at_sign_in(setting: &str, last: Option<u8>, default: u8, awcc_running: bool) -> Option<u8> {
    match setting {
        _ if awcc_running => None,
        KEEP => None,
        LAST => Some(last.unwrap_or(default)),
        id => parse_profile(id).filter(|p| *p != GMODE),
    }
}

/// The mode to put back after sleep: the one it slept in, G-Mode included. None when it isn't known, or AWCC
/// runs. Setting a mode that is already set writes nothing (`control::set_profile` reads it first).
pub fn after_wake(asleep_in: Option<u8>, awcc_running: bool) -> Option<u8> {
    asleep_in.filter(|_| !awcc_running)
}

/// The mode the person last chose, kept on disk next to the logs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Chosen {
    pub mode: String,
}

pub fn default_path() -> PathBuf {
    crate::paths::state_dir().join("mode.json")
}

/// Remembers a confirmed choice. G-Mode is a burst, not a resting mode, so it isn't remembered.
pub fn remember(p: &Path, mode: u8) -> std::io::Result<()> {
    let id = format!("0x{mode:02X}");
    if mode == GMODE || !crate::PROFILES.contains(&id.as_str()) || last(p) == Some(mode) {
        return Ok(());
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(&Chosen { mode: id }).unwrap_or_default())?;
    std::fs::rename(&tmp, p)
}

/// The remembered mode; None when there is none or the file isn't a resting mode.
pub fn last(p: &Path) -> Option<u8> {
    let c: Chosen = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    if !valid(&c.mode) {
        return None;
    }
    parse_profile(&c.mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_in_sets_the_last_choice_then_the_default() {
        assert_eq!(at_sign_in(LAST, Some(0xA1), 0xA0, false), Some(0xA1));
        assert_eq!(at_sign_in(LAST, None, 0xA0, false), Some(0xA0), "nothing chosen yet");
        assert_eq!(at_sign_in("0xA3", Some(0xA1), 0xA0, false), Some(0xA3), "a fixed mode wins");
        assert_eq!(at_sign_in(KEEP, Some(0xA1), 0xA0, false), None);
        assert_eq!(at_sign_in("0xAB", None, 0xA0, false), None, "never G-Mode");
        assert_eq!(at_sign_in("nonsense", None, 0xA0, false), None);
    }

    #[test]
    fn nothing_is_set_while_awcc_runs() {
        assert_eq!(at_sign_in(LAST, Some(0xA1), 0xA0, true), None);
        assert_eq!(at_sign_in("0xA3", None, 0xA0, true), None);
        assert_eq!(after_wake(Some(0xA1), true), None);
    }

    #[test]
    fn waking_goes_back_to_the_mode_it_slept_in() {
        assert_eq!(after_wake(Some(0xAB), false), Some(0xAB), "G-Mode too: it was on when the lid closed");
        assert_eq!(after_wake(None, false), None, "unknown: left alone");
    }

    #[test]
    fn the_choice_survives_a_restart_and_g_mode_does_not_replace_it() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub").join("mode.json");
        assert_eq!(last(&p), None);
        remember(&p, 0xA1).unwrap();
        assert_eq!(last(&p), Some(0xA1));
        remember(&p, GMODE).unwrap();
        assert_eq!(last(&p), Some(0xA1), "G-Mode isn't remembered");
        remember(&p, 0x00).unwrap();
        assert_eq!(last(&p), Some(0xA1), "nor an unknown id");
        remember(&p, 0xA3).unwrap();
        assert_eq!(last(&p), Some(0xA3));
        assert!(!p.with_extension("json.tmp").exists());
        for bad in ["garbage", r#"{"mode":"0xAB"}"#, r#"{"mode":"0x99"}"#, r#"{"mode":"last"}"#] {
            std::fs::write(&p, bad).unwrap();
            assert_eq!(last(&p), None, "{bad}");
        }
    }

    #[test]
    fn settings_take_resting_modes_only() {
        for ok in ["last", "keep", "0xA3", "0xA0", "0xA1", "0xA4", "0xA5"] {
            assert!(valid(ok), "{ok}");
        }
        for bad in ["0xAB", "0x99", "", "Last"] {
            assert!(!valid(bad), "{bad}");
        }
    }
}
