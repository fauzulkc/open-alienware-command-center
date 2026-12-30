//! Start at sign-in. Alien Cockpit needs administrator rights for live readings, and a Run-key entry would ask
//! for them (one UAC prompt) at every sign-in; a Task Scheduler task "at log on, with highest privileges"
//! starts it elevated without asking. Creating that task needs administrator rights once, which the app has
//! whenever it reads the firmware directly. The task starts the app in the tray (`--autostart`), no window.
//! Only the person turns this on, from Settings. Creating the task is the app's (`app/src-tauri/src/autostart.rs`):
//! it starts the app's own exe.

pub const TASK_NAME: &str = "Alien Cockpit OSS";
pub const AUTOSTART_ARG: &str = "--autostart";

/// The task, as Task Scheduler's XML. `schtasks /Create` can't say these, and its defaults are wrong for this
/// app: it doesn't start on battery, is stopped when the charger is unplugged, ends after 3 days and runs below
/// normal priority.
pub fn task_xml(exe: &str, user: &str) -> String {
    let (exe, user) = (xml_escape(exe), xml_escape(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts Alien Cockpit OSS in the tray at sign-in.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>{AUTOSTART_ARG}</Arguments></Exec></Actions>
</Task>"#
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The program a task's XML starts (without the quotes `schtasks` put around it).
pub fn task_exe(xml: &str) -> Option<String> {
    let s = xml.split_once("<Command>")?.1.split_once("</Command>")?.0;
    Some(s.trim().trim_matches('"').replace("&quot;", "").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

/// Whether this copy should write the task again at start: it points at a program that is gone, or at another
/// copy while this one is the installed one, or it is this copy's with the old settings. A copy run from a build
/// folder never takes the task from a working one, and a task switched off in Task Scheduler is left alone.
/// No task at all (`None`) while the setting is on: an upgrade that uninstalled the old version first took it
/// away, so the installed copy puts it back.
pub fn should_refresh(xml: Option<&str>, setting_on: bool, me: &str, me_installed: bool, exists: &dyn Fn(&str) -> bool) -> bool {
    let Some(xml) = xml else { return setting_on && me_installed };
    let Some(exe) = task_exe(xml) else { return false };
    let settings = xml.split_once("<Settings>").and_then(|(_, r)| r.split_once("</Settings>")).map_or("", |(s, _)| s);
    if settings.contains("<Enabled>false</Enabled>") {
        return false;
    }
    if exe.eq_ignore_ascii_case(me) {
        return !(settings.contains("<ExecutionTimeLimit>PT0S<") && settings.contains("<StopIfGoingOnBatteries>false<"));
    }
    me_installed || !exists(&exe)
}

/// Asks the running copy to quit (its fans and lights put back first); the installer uses it before it
/// replaces or removes the program. Without a running copy nothing starts.
pub const QUIT_ARG: &str = "--quit";

pub fn asked_to_quit(args: &[String]) -> bool {
    args.iter().skip(1).any(|a| a == QUIT_ARG)
}

/// Linux: an XDG autostart entry (`~/.config/autostart/alien-cockpit.desktop`) that starts the app in the
/// tray at sign-in. No elevation is involved: readings need none, and changes are allowed by the udev rule.
/// `exe` is the program to start (an AppImage's own path when run from one: `$APPIMAGE`).
pub fn desktop_entry(exe: &str) -> String {
    // The desktop entry spec: a path with spaces or quotes goes in double quotes, `\` and `"` escaped.
    let quoted = if exe.contains([' ', '"', '\\']) { format!("\"{}\"", exe.replace('\\', "\\\\").replace('"', "\\\"")) } else { exe.to_string() };
    format!("[Desktop Entry]\nType=Application\nName=Alien Cockpit OSS\nComment=Starts Alien Cockpit OSS in the tray at sign-in\nExec={quoted} {AUTOSTART_ARG}\nIcon=alien-cockpit\nTerminal=false\nX-GNOME-Autostart-enabled=true\n")
}

/// The autostart entry's file name.
pub const DESKTOP_FILE: &str = "alien-cockpit.desktop";

/// Whether this start came from the sign-in task (start in the tray, no window).
pub fn started_at_sign_in(args: &[String]) -> bool {
    args.iter().any(|a| a == AUTOSTART_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_starts_the_app_elevated_in_the_tray_and_keeps_it_running() {
        let x = task_xml(r"C:\Program Files\A & B\alien-cockpit.exe", r"X17\owner");
        for want in [r"<Command>C:\Program Files\A &amp; B\alien-cockpit.exe</Command>", "<Arguments>--autostart</Arguments>", "<RunLevel>HighestAvailable</RunLevel>", r"<LogonTrigger><UserId>X17\owner</UserId>", "<DisallowStartIfOnBatteries>false<", "<StopIfGoingOnBatteries>false<", "<ExecutionTimeLimit>PT0S<"] {
            assert!(x.contains(want), "{want}\n{x}");
        }
        assert_eq!(task_exe(&x).as_deref(), Some(r"C:\Program Files\A & B\alien-cockpit.exe"));
        assert_eq!(task_exe("<Task/>"), None);
    }

    /// The task made by `schtasks` in November 2026, as Windows exports it: its program is gone since.
    #[test]
    fn a_task_left_behind_is_pointed_at_this_copy() {
        let old = r#"<Task><Settings><DisallowStartIfOnBatteries>true</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>true</StopIfGoingOnBatteries></Settings><Actions><Exec><Command>"D:\old\alien-cockpit.exe"</Command></Exec></Actions></Task>"#;
        let should_refresh = |xml: &str, me: &str, installed: bool, exists: &dyn Fn(&str) -> bool| super::should_refresh(Some(xml), true, me, installed, exists);
        let (gone, there): (&dyn Fn(&str) -> bool, &dyn Fn(&str) -> bool) = (&|_| false, &|_| true);
        assert_eq!(task_exe(old).as_deref(), Some(r"D:\old\alien-cockpit.exe"));
        assert!(should_refresh(old, r"C:\new\alien-cockpit.exe", false, gone), "its program is gone");
        assert!(!should_refresh(old, r"C:\new\alien-cockpit.exe", false, there), "a build folder doesn't take it over");
        assert!(should_refresh(old, r"C:\Program Files\x\alien-cockpit.exe", true, there), "the installed copy does");
        assert!(should_refresh(old, r"d:\OLD\alien-cockpit.exe", false, there), "its own, with the battery limits");
        let off = old.replace("<Settings>", "<Settings><Enabled>false</Enabled>");
        assert!(!should_refresh(&off, r"C:\new\alien-cockpit.exe", true, gone), "switched off by the person");
        let new = task_xml(r"C:\Program Files\x\alien-cockpit.exe", "u");
        assert!(!should_refresh(&new, r"C:\Program Files\x\alien-cockpit.exe", true, there), "nothing to do");
        assert!(!should_refresh("<Task/>", "x", true, gone));
        assert!(super::should_refresh(None, true, "x", true, gone), "an upgrade took the task away");
        assert!(!super::should_refresh(None, false, "x", true, gone), "never switched on");
        assert!(!super::should_refresh(None, true, "x", false, gone), "a build folder doesn't make one");
    }

    #[test]
    fn a_quit_request_is_recognised() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(asked_to_quit(&a(&["x.exe", "--quit"])));
        assert!(!asked_to_quit(&a(&["x.exe"])) && !asked_to_quit(&a(&["--quit"])));
    }

    #[test]
    fn the_linux_entry_starts_the_tray_at_sign_in() {
        let e = desktop_entry("/opt/Alien Cockpit/alien-cockpit");
        assert!(e.starts_with("[Desktop Entry]\nType=Application\n"), "{e}");
        assert!(e.contains("Exec=\"/opt/Alien Cockpit/alien-cockpit\" --autostart\n"), "{e}");
        assert!(desktop_entry("/usr/bin/alien-cockpit").contains("Exec=/usr/bin/alien-cockpit --autostart\n"));
    }

    #[test]
    fn a_sign_in_start_is_recognised() {
        assert!(started_at_sign_in(&["alien-cockpit.exe".into(), "--autostart".into()]));
        assert!(!started_at_sign_in(&["alien-cockpit.exe".into(), "--after".into(), "12".into()]));
    }
}
