//! Start at sign-in: the Task Scheduler task that starts the app elevated in the tray. Its arguments and the
//! sign-in check are cockpit-core's `autostart`; creating or deleting the task (it starts this exe) is here.

pub use cockpit_core::autostart::*;

/// Creates or deletes the task. Needs administrator rights.
#[cfg(windows)]
pub fn set(enable: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    if !crate::elevate::is_elevated() {
        return Err("Starting at sign-in needs Alien Cockpit running as administrator once to set it up. Use \"Get live readings\" first.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let user = std::env::var("USERDOMAIN").map(|d| format!("{d}\\")).unwrap_or_default() + &std::env::var("USERNAME").map_err(|e| e.to_string())?;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("schtasks.exe").args(schtasks_args(enable, &exe.to_string_lossy(), &user)).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() || (!enable && String::from_utf8_lossy(&out.stderr).contains("cannot find")) {
        Ok(())
    } else {
        Err(format!("Task Scheduler said: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Linux: writes or removes `~/.config/autostart/alien-cockpit.desktop` (XDG autostart).
#[cfg(not(windows))]
pub fn set(enable: bool) -> Result<(), String> {
    let dir = dirs_autostart().ok_or("no home folder to put the autostart entry in")?;
    let file = dir.join(DESKTOP_FILE);
    if !enable {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", file.display())),
            _ => Ok(()),
        };
    }
    // From an AppImage the program is the AppImage itself, not the copy mounted while it runs.
    let exe = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty()).map(Ok).unwrap_or_else(|| std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string()))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&file, desktop_entry(&exe)).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(not(windows))]
fn dirs_autostart() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))).map(|c| c.join("autostart"))
}
