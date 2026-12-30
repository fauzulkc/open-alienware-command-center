//! Start at sign-in: the Task Scheduler task that starts the app elevated in the tray. Its arguments and the
//! sign-in check are cockpit-core's `autostart`; creating or deleting the task (it starts this exe) is here.

pub use cockpit_core::autostart::*;

/// Creates or deletes the task. Needs administrator rights.
#[cfg(windows)]
pub fn set(enable: bool) -> Result<(), String> {
    if !crate::elevate::is_elevated() {
        return Err("Starting at sign-in needs Alien Cockpit running as administrator once to set it up. Use \"Get live readings\" first.".into());
    }
    if !enable {
        return task::delete();
    }
    task::register(&task_xml(&me()?, &user()?), false)
}

/// At start, elevated: writes the task again when it should (see `should_refresh`). `setting_on` is the person's
/// switch in Settings; without it no task is ever created.
#[cfg(windows)]
pub fn refresh(setting_on: bool) -> Result<bool, String> {
    if !crate::elevate::is_elevated() {
        return Ok(false);
    }
    let xml = task::read()?;
    let me = me()?;
    let installed = std::env::var_os("ProgramFiles").is_some_and(|p| std::path::Path::new(&me).starts_with(p));
    if !should_refresh(xml.as_deref(), setting_on, &me, installed, &|p| std::path::Path::new(p).exists()) {
        return Ok(false);
    }
    task::register(&task_xml(&me, &user()?), false).map(|_| true)
}

#[cfg(windows)]
fn me() -> Result<String, String> {
    Ok(std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned())
}

#[cfg(windows)]
fn user() -> Result<String, String> {
    Ok(std::env::var("USERDOMAIN").map(|d| format!("{d}\\")).unwrap_or_default() + &std::env::var("USERNAME").map_err(|e| e.to_string())?)
}

/// Whether a copy of the app runs in this session (the single-instance plugin's window).
#[cfg(windows)]
pub fn running(identifier: &str) -> bool {
    use windows::core::PCWSTR;
    let wide = |s: String| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (class, name) = (wide(format!("{identifier}-sic")), wide(format!("{identifier}-siw")));
    unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(PCWSTR(class.as_ptr()), PCWSTR(name.as_ptr())) }.is_ok_and(|h| !h.is_invalid())
}

/// Task Scheduler over COM, on a thread of its own (so the caller's COM apartment doesn't matter).
#[cfg(windows)]
mod task {
    use super::TASK_NAME;
    use windows::core::BSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::TaskScheduler::{ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_VALIDATE_ONLY};
    use windows::Win32::System::Variant::VARIANT;

    /// ERROR_FILE_NOT_FOUND as an HRESULT: there is no such task.
    const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;

    fn with<T: Send + 'static>(f: impl FnOnce(&ITaskFolder) -> windows::core::Result<T> + Send + 'static) -> windows::core::Result<T> {
        std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let r = (|| {
                let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                let none = VARIANT::default();
                s.Connect(&none, &none, &none, &none)?;
                f(&s.GetFolder(&BSTR::from("\\"))?)
            })();
            CoUninitialize();
            r
        })
        .join()
        .unwrap_or_else(|_| Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)))
    }

    fn said(e: windows::core::Error) -> String {
        format!("Task Scheduler said: {}", e.message())
    }

    pub fn read() -> Result<Option<String>, String> {
        match with(|f| unsafe { f.GetTask(&BSTR::from(TASK_NAME))?.Xml() }.map(|x| x.to_string())) {
            Ok(x) => Ok(Some(x)),
            Err(e) if e.code().0 == NOT_FOUND => Ok(None),
            Err(e) => Err(said(e)),
        }
    }

    /// Registers the task; with `check_only`, Windows checks the XML and changes nothing.
    pub fn register(xml: &str, check_only: bool) -> Result<(), String> {
        let xml = xml.to_string();
        let flags = if check_only { TASK_VALIDATE_ONLY } else { TASK_CREATE_OR_UPDATE };
        with(move |f| unsafe {
            let none = VARIANT::default();
            // A checked task comes back as no object at all, which the binding reports as an error with S_OK.
            match f.RegisterTask(&BSTR::from(TASK_NAME), &BSTR::from(xml.as_str()), flags.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none) {
                Err(e) if e.code().is_err() => Err(e),
                _ => Ok(()),
            }
        })
        .map_err(said)
    }

    pub fn delete() -> Result<(), String> {
        match with(|f| unsafe { f.DeleteTask(&BSTR::from(TASK_NAME), 0) }) {
            Err(e) if e.code().0 != NOT_FOUND => Err(said(e)),
            _ => Ok(()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Windows itself accepts the XML (checked only: nothing is registered), and refuses a broken one.
        #[test]
        fn windows_accepts_the_task() {
            let user = super::super::user().unwrap();
            let xml = super::super::task_xml(r"C:\Program Files\Alien Cockpit OSS\alien-cockpit.exe", &user);
            let before = read();
            register(&xml, true).unwrap();
            assert!(register(&xml.replace("PT0S", "soon"), true).is_err());
            assert_eq!(read(), before, "checking changes nothing");
        }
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
