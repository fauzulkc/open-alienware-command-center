//! Where the app and the command line keep their files, one place for both.
//!
//! | | Windows | Linux (XDG Base Directory) |
//! |---|---|---|
//! | settings (`settings.json`) | `%APPDATA%\Alien Cockpit OSS` | `$XDG_CONFIG_HOME/alien-cockpit` (`~/.config/alien-cockpit`) |
//! | state (daily logs, `raised.json`) | `%APPDATA%\Alien Cockpit OSS` | `$XDG_STATE_HOME/alien-cockpit` (`~/.local/state/alien-cockpit`) |
//!
//! The CLI's `--config-dir DIR` puts both in `DIR`, as before.

use std::path::PathBuf;

/// The folder name on Windows (kept as it was, so existing settings stay found).
pub const WINDOWS_DIR: &str = "Alien Cockpit OSS";
/// The folder name on Linux and other XDG systems.
pub const XDG_DIR: &str = "alien-cockpit";

/// Settings.
pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        dirs::config_dir().unwrap_or_default().join(WINDOWS_DIR)
    } else {
        dirs::config_dir().unwrap_or_default().join(XDG_DIR)
    }
}

/// Logs and the crash-recovery record: `$XDG_STATE_HOME` on Linux, the settings folder on Windows.
pub fn state_dir() -> PathBuf {
    if cfg!(windows) {
        config_dir()
    } else {
        dirs::state_dir().or_else(|| dirs::home_dir().map(|h| h.join(".local/state"))).unwrap_or_default().join(XDG_DIR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_own_place() {
        let (c, s) = (config_dir(), state_dir());
        if cfg!(windows) {
            assert!(c.ends_with(WINDOWS_DIR) && c == s);
        } else {
            assert!(c.ends_with(XDG_DIR) && s.ends_with(XDG_DIR));
            assert!(s.to_string_lossy().contains("state"), "{}", s.display());
        }
    }
}
