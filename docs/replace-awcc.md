# Using Alien Cockpit instead of Alienware Command Center

How to make Alien Cockpit OSS the program that starts with Windows and runs the laptop, in steps that can each
be undone. For the Alienware x17 R2 with BIOS 1.32.0, the only machine it changes anything on.

**Not proven yet:** the firmware interface comes from the BIOS and Windows' own driver, not from Alienware
Command Center (AWCC), so modes and fans should work with AWCC gone. Nobody has run it that way for long.
Keep AWCC installed until you have.

## What takes over what

| AWCC | Alien Cockpit |
|---|---|
| Sets the thermal mode at sign-in | Same: the mode you last chose, a fixed one, or none (Thermals page) |
| Puts the mode back after sleep | Same: the mode it slept in, G-Mode included |
| Fn+F1 | Toggles G-Mode, or steps through the modes |
| Keyboard lighting | Per-key colours, put back at sign-in and after sleep |
| Fan curves of your own | Not applied yet; boost and the emergency rule are |
| A mode per game | Not applied yet |
| Dolby page, performance overlay, GPU overclocking | None: these go with AWCC |

While AWCC runs, Alien Cockpit leaves the mode at sign-in and after sleep to it, and takes Fn+F1 only where
AWCC can't hear it. It takes over by itself when AWCC isn't running.

## Steps

1. **Install Alien Cockpit** with the installer from Releases. It goes into Program Files, where only an
   administrator can change it. That matters because it starts as administrator.
2. **Settings → Start at sign-in** on. An older sign-in task is pointed at the installed copy the first time
   it runs. Restart and check that it is in the tray.
3. **Back up AWCC's lighting** if you made your own there: copy
   `%LOCALAPPDATA%\Alienware\Alienware Command Center\FX\FXRepository.db` and the folder
   `%ProgramData%\Alienware\Alienware Command Center\FXMetadata`.
4. **Stop AWCC from starting**: in Services, set *Dell TechHub* to **Manual** and restart. Not *Disabled*:
   Dell's installers fail when they can't start it. Parts of SupportAssist wait too.
5. **Use it for a week**: the modes, Fn+F1, the lights, sleep and the lid, on battery and on the charger.
6. Only then think about uninstalling AWCC. Keep *Alienware Update* and *Dell Client Management Service*
   (BIOS and drivers).

**Undo:** set *Dell TechHub* back to **Automatic (Delayed Start)** and restart. AWCC is back as it was.

The service check on the Health page follows this. Without *Start at sign-in*, Dell TechHub on Manual is
critical, because nothing would answer the boost key. With it on, Manual is fine.
