Alien Cockpit OSS {{VERSION}}: an open-source replacement for Alienware Command Center. Fans, thermal modes,
per-key lighting and readings in one small app, on Windows and Linux.

## Read first

- **It changes fan and thermal settings on real hardware.** Use it at your own risk; no warranty (MIT).
- **Writes only on verified hardware:** Alienware x17 R2 with BIOS 1.32.0. On any other model or BIOS it
  reads only and refuses to change modes or fans.
- **Linux:** built and tested on fixtures and in a container, not yet run on an x17 under Linux.
- **Not code-signed.** Windows SmartScreen will warn on first run: More info → Run anyway. Check the file
  against `SHA256SUMS.txt` first.
- Close Alienware Command Center before switching modes here: one program should drive the fans.

## Downloads

| File | For |
|---|---|
| `Alien-Cockpit-OSS_{{VERSION}}_windows_x64-setup.exe` | Windows 10/11, the one to take: installs the app and `cockpit.exe` into Program Files. Needs an administrator. |
| `Alien-Cockpit-OSS_{{VERSION}}_windows_x64.zip` | The same two programs without an installer. Unzip and run. |
| `*.deb` | Ubuntu, Debian and relatives: the app, `cockpit`, and the udev rule for access without root. |
| `*.AppImage` | Other Linux (glibc 2.39+: Ubuntu 24.04+, Fedora 40+, Debian 13+). `chmod +x`, then run. |
| `cockpit_{{VERSION}}_linux_x86_64` | The command line alone, for Linux. |
| `SHA256SUMS.txt` | Checksums for every file above. |

To use it instead of Alienware Command Center, step by step:
https://github.com/fauzulkc/open-alienware-command-center/blob/main/docs/replace-awcc.md

**Start at sign-in** is a switch in Settings, off by default: a Task Scheduler task on Windows (starts in the
tray as administrator, no prompt each time), an entry in `~/.config/autostart` on Linux.

Site: https://fauzulkc.github.io/open-alienware-command-center/
