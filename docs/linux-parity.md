# Linux parity

Every feature the Windows build has, where it comes from on Windows and on Linux, and how far Linux is.
Status: **done** (works on Linux as on Windows), **partial** (works, with the limit stated), **missing**,
**n/a** (a Windows thing with nothing to port: Linux answers that there is none).

The [gap map at the start](#gap-map-at-the-start) (commit `c144474`) is kept below; this table is the status
after the Linux work (2026-11-28). How each part was checked is under [Verification](#verification).

## Status now

| Feature | Windows source | Linux source | Status | Notes |
|---|---|---|---|---|
| Temperatures (CPU, GPU) | AWCC WMI (`hw::reader`, `hw::wmi`) | `hw::linux::LinuxSysfs`: alienware-wmi hwmon; else coretemp / k10temp (CPU), amdgpu / nouveau hwmon or NVML (GPU) | done | NVML is asked only while the GPU is awake (asking wakes it); asleep reads as no value, never as stale |
| Fan RPM, % of max, zones | AWCC WMI | alienware-wmi hwmon (`fanN_input`, `_max`, `pwmN_auto_channels_temp`) | done | Needs a kernel with AWCC hwmon (6.15+); older kernels say so |
| Fault rules (fan pair, stuck reading, zone stopped, stale sensor) | `hw::reader` + `oem-alienware::rules` | the same rules in `LinuxSysfs::snapshot` | done | |
| Thermal modes | AWCC WMI, gated (`hw::control`) | platform_profile class device (legacy ACPI file as fallback), same gates | done | "thermal modes aren't supported on this kernel" when the driver lists none (`linux::Support`); writes need the udev rule's group or root |
| G-Mode | AWCC 0xAB | `performance` is Full Speed (0xA4) on the x17: the driver's DMI entry gives it no G-Mode | done (as the driver allows) | Off by default and never forced; `alienware_wmi.force_gmode=1` makes `performance` G-Mode and Alien Cockpit reads that back (debugfs, command line, modprobe.d) |
| Boost key (Fn+F1) | Raw Input scancode 0x68 | evdev: `KEY_F17` (USB keyboard, HID F17 = set-1 0x68) or `MSC_SCAN 0x68` (PS/2) | partial | Read-only, never grabbed; needs the `input` group. Which code the x17 R2 sends under Linux isn't confirmed on the hardware yet |
| Fan boost | AWCC WMI | `fanN_boost` (kernel 6.15+), 0..=100 1:1, same gates | done | Needs the udev rule's group or root; older kernels say "not supported on this kernel" |
| Emergency fan rule | `cockpit-core::modes` + backend | same, through `Machine` / `platform.rs` | done | App and `cockpit guard` |
| CPU and GPU clocks | PDH + NVML (`hw::clocks::win`) | cpufreq (P/E cores from `cpu_atom`), NVML via `libnvidia-ml.so.1` (`hw::clocks::linux`) | done | |
| Where the power goes | PDH energy meter + NVML + WMI battery | RAPL powercap + NVML + power_supply | partial | RAPL counters are root-only on Linux since 5.10 (CVE-2020-8694); the udev rule's opt-in line (off by default) or root shows them. On AC the adapter's power isn't reported on either system |
| Battery wear | WMI `root\wmi` | `/sys/class/power_supply` (energy or charge × voltage) | done | |
| Disk wear | `MSFT_StorageReliabilityCounter` (admin) | NVMe SMART log through Get Log Page (read-only), temperature from the nvme hwmon | partial | Wear, hours and media errors need root (`sudo cockpit health`), as Windows needs admin; temperature for everyone |
| Crashes, hardware errors, sudden shutdowns | System event log | systemd journal (kernel log: MCE, AER, EDAC; oops, lockups), systemd-pstore, boots without a shutdown message | done | Needs the `systemd-journal` (or `adm`) group to see system messages; says so otherwise |
| Dell services drift | Windows services | — | n/a | `drift` says there are none (exit 0) |
| Lighting: device discovery | SetupDi + HidP caps (`alienfx::probe`) | hidraw from sysfs, report descriptor parsed into the same caps (`alienfx::hidraw`, `hiddesc`) | done | |
| Lighting: writes (colours, groups, keys, brightness, effects, on/off) | `HidD_*` (`HidDevice`) | `HIDIOCSFEATURE` / `HIDIOCGFEATURE` / `write` / `HIDIOCGINPUT` (`HidrawDevice`), same allow-list | done | The udev rule gives the signed-in user the two devices (uaccess). Not yet run against the real keyboard under Linux |
| AWCC pause around writes | `NtSuspendProcess` | — | n/a | No AWCC on Linux |
| AWCC look: show, restore, import | AWCC's `FXRepository.db` (read-only copy) | — | n/a | `show` says there is none, `restore-awcc` only hands lighting back (nothing written), `import-awcc` is refused |
| Day and night | sun from the Windows zone's city | `localtime_r`; the IANA zone's city from the same list, else `zone1970.tab` | done | One city list for both systems (`daylight::CITIES`: every Windows zone's city plus about 60 more, each with its Windows id and IANA zone) |
| Keyboard clock | `GetLocalTime` | `localtime_r` | done | |
| Reactive glow / key-press effects | Raw Input (read-only) | evdev (read-only, never grabbed) | done | Needs the `input` group (opt-in); without it the effects run without key presses and say why |
| Mouse trail (glow, uncover, reveal, boost, screen colour) | `GetCursorPos` + `GetPixel` | X11: `QueryPointer` + `GetImage`; Wayland: mouse and touchpad motion added up | partial | X11 done. Wayland keeps the pointer private: the trail follows motion approximately (re-aligns at the edges), has no screen colour, and needs the `input` group |
| Screen mirror | DXGI Desktop Duplication / GDI | X11: `GetImage` rows (~1 MB a frame at 4K); Wayland: ScreenCast portal + PipeWire (feature `wayland`, on in the packages) | partial | X11 checked against a real X server. The Wayland path compiles and is in the packages but hasn't run against a live compositor here; the desktop asks once, then a restore token is kept |
| Power rules for lighting | `WM_POWERBROADCAST` (suspend, resume, lid, display, Energy Saver) | resume (boot vs monotonic clock), lid (`/proc/acpi/button`), panel (DRM `dpms`), polled every 2 s | partial | A suspend can't be seen coming without logind's inhibitor, so the keyboard isn't darkened before sleep (the firmware turns it off for the sleep); Energy Saver has no Linux counterpart here |
| Daily log | `%APPDATA%\Alien Cockpit OSS\logs` | `$XDG_STATE_HOME/alien-cockpit/logs`, local dates | done | |
| Settings | `%APPDATA%\Alien Cockpit OSS\settings.json` | `$XDG_CONFIG_HOME/alien-cockpit/settings.json` | done | |
| Crash recovery of raised fans | `raised.json` | `$XDG_STATE_HOME/alien-cockpit/raised.json` | done | |
| Start at sign-in | Task Scheduler task (elevated) | XDG autostart entry (`~/.config/autostart/alien-cockpit.desktop`; `$APPIMAGE` when run from one) | done | |
| Elevation prompt | UAC relaunch | — | n/a | Readings need no root; changes come from the udev rule |
| Hardware service | SYSTEM service + pipe | — | n/a | Linux reads sysfs as any user |
| App: builds and runs | WebView2 | WebKitGTK 4.1 (`platform.rs` for direct firmware access, cfg gates) | done | Built in the container and run there under Xvfb with demo data. WebKitGTK's DMA-BUF renderer is turned off without a GPU or with NVIDIA's driver (`webview.rs`); the window is made only when shown, so a sign-in start runs no WebKit |
| Performance budget | `docs/performance.md` | the same budget, `scripts/perf-snapshot-linux.sh` | partial | Tray only 56 MB, 1.4 % (in budget). Window open 396 MB, ~70 % of a core under software rendering (over budget); not yet measured on the laptop's GPU |
| App: tray icon | Tauri tray | Tauri tray (libayatana-appindicator) | done | Menu: status line, Open, Quit; appindicator has no left-click or tooltip |
| Notifications | Tauri notification plugin | the same (D-Bus notifications) | done | |
| Packaging | `tauri build --no-bundle` (exe) | .deb (app, `cockpit`, udev rule, tmpfiles entry, `alien-cockpit` group) and AppImage, built in `packaging/linux/Dockerfile` | done | Built on Ubuntu 24.04 (PipeWire 1.0 headers), so the AppImage needs glibc 2.39+ |
| CLI `info`, `status`, `modes`, `mode`, `fans`, `fan`, `guard` | AWCC / service | `--backend linux` (auto on Linux) | done | `info` lists what the kernel supports |
| CLI `clocks`, `health` | Windows | Linux readers | done | |
| CLI `drift`, `games`, `lighting show` | Windows | — | n/a | Answer "none on this system", exit 0 |
| CLI `lighting probe`, every write | Windows | hidraw | done | |
| CLI `lighting reactive`, `mouse`, `screen`, `live` | Windows | evdev, X11 / Wayland | done (same limits as above) | |
| CLI `log`, `settings`, `boost-key`, `udev-rules` | both | both | done | `udev-rules` is new: prints the rule |
| Tests without hardware | recorded AWCC capture | fixture trees (sysfs, hidraw descriptors, SMART log, journal lines, evdev capabilities) on both systems; X11 under Xvfb | done | The trees are synthesized from the kernel ABI and Windows' readings; `scripts/capture-linux-tree.sh` replaces them with a real capture |

## What stays partial, and why

- **Boost key code.** Fn+F1 is scancode 0x68 on Windows. Linux gets it as `KEY_F17` from a USB keyboard or as
  `MSC_SCAN 0x68` from a PS/2 one; both are handled, but which the x17 R2 sends hasn't been seen on the
  hardware (it may need a hwdb entry if the kernel maps it to nothing at all).
- **Mouse trail on Wayland.** Wayland gives no program the pointer's position, by design. The trail follows
  relative motion instead: close, not exact, and without the screen colour under the pointer.
- **Screen mirror on Wayland.** Compiled and packaged, not yet run against GNOME or KDE here (the container
  has no compositor with a portal). X11 is checked against a real X server.
- **CPU power** needs root or the opt-in udev line: Linux restricts the RAPL counters on purpose.
- **Disk wear** needs root, as Windows needs admin.
- **Darkening before sleep.** Needs a logind inhibitor (D-Bus); not done, the firmware darkens the keyboard for
  the sleep itself and the look is written again on resume.
- **Nothing here has run on the x17 R2 under Linux yet.** Every hardware path is covered by fixture tests and
  the same gates as Windows; the first run on the laptop should start with `cockpit info`, `cockpit lighting
  probe` and `sudo scripts/capture-linux-tree.sh` (all read-only).

## Verification

- `cargo test --workspace` on Windows, and `cargo test --workspace --exclude alien-cockpit` in WSL
  (Ubuntu 26.04): fixture trees, descriptors, SMART bytes, journal lines, evdev capabilities, the CLI's Linux
  answers. The app crate's tests run in the build container.
- The CLI in WSL against the real (virtual) system: `health` (battery, journal), `clocks` (no cpufreq in WSL:
  said), `lighting probe` (no devices: said), `drift`, `games`, `log`, `settings`, the dry runs.
- `scripts/test-linux-x11.sh` in the build image: the X11 pointer (moved with xdotool) and screen (a solid
  root colour) read back under Xvfb.
- `packaging/linux/build.sh` in the build image: tests, `cockpit` with `wayland`, the app, the .deb and the
  AppImage.
- `scripts/perf-linux-container.sh`: the .deb installed in the image, the app run under Xvfb with demo data,
  measured (see `docs/performance.md`).

## Gap map at the start

Taken at commit `c144474`, before the Linux work; the plan column is what closed each gap.

| Feature | Windows source | Linux source at the start | Status | Plan |
|---|---|---|---|---|
| Temperatures (CPU, GPU) | AWCC WMI (`hw::reader`, `hw::wmi`) | `hw::linux::LinuxSysfs`: the alienware-wmi hwmon only | partial | Fall back to coretemp / k10temp for the CPU and NVML (only while the GPU is awake) or amdgpu / nouveau for the GPU when the driver has no AWCC hwmon |
| Fan RPM, % of max, zones | AWCC WMI | alienware-wmi hwmon (`fanN_input`, `_max`, `pwmN_auto_channels_temp`) | done | Keep; fixture tests on a captured-shape tree |
| Fault rules (fan pair, stuck reading, zone stopped, stale sensor) | `hw::reader` + `oem-alienware::rules` | Same rules in `LinuxSysfs::snapshot` | done | — |
| Thermal modes | AWCC WMI, gated (`hw::control`) | platform_profile class device / legacy ACPI file, same gates | partial | A clear "not supported on this kernel" state instead of a failed open; write access without root |
| Boost key target, G-Mode | AWCC; G-Mode 0xAB | `performance` is Full Speed on the x17 (driver has no G-Mode quirk for it); `force_gmode` detected | partial | Document that G-Mode stays off by default; listen for the boost key (Fn+F1) on Linux |
| Fan boost | AWCC WMI | `fanN_boost` (kernel 6.15+), same gates | partial | Write access without root; "not supported on this kernel" before 6.15 |
| Emergency fan rule | `cockpit-core::modes` + backend | Same, through `Machine` | done (CLI) / missing (app) | App on Linux |
| CPU and GPU clocks | PDH counters + NVML (`hw::clocks::win`) | none | missing | cpufreq for every core (P/E from `cpu_atom`), NVML via `libnvidia-ml.so.1` |
| Where the power goes | PDH energy meter + NVML + WMI battery | none | missing | RAPL powercap counters (root-only since 5.10; opt-in udev line), NVML power, power_supply rate |
| Battery wear | WMI `root\wmi` | none | missing | `/sys/class/power_supply` (energy or charge) |
| Disk wear | `MSFT_StorageReliabilityCounter` (admin) | none | missing | NVMe SMART log via Get Log Page (read-only, root), temperature from the nvme hwmon for everyone |
| Crashes, hardware errors, sudden shutdowns | System event log | none | missing | systemd journal (kernel log, boots without a shutdown message) and systemd-pstore |
| Dell services drift | Windows services | — | n/a | Say there are none on Linux (not an error) |
| Lighting: device discovery | SetupDi + HidP caps (`alienfx::probe`) | none | missing | hidraw from sysfs, report descriptor parsed into the same caps |
| Lighting: writes (colours, groups, keys, brightness, effects, on/off) | `HidD_*` (`alienfx::device::HidDevice`) | none (`WINDOWS_ONLY`) | missing | `HIDIOCSFEATURE` / `HIDIOCGFEATURE` / `write` / `HIDIOCGINPUT` on hidraw; udev rule so no root |
| AWCC pause around writes | `NtSuspendProcess` | — | n/a | No AWCC on Linux: nothing to pause |
| AWCC look: show, restore, import | AWCC's `FXRepository.db` (read-only copy) | — | n/a | No AWCC on Linux: show says so, restore only stops writing, import is refused |
| Day and night | sun from the Windows time zone's city | UTC, no zone | missing | `localtime_r`, IANA zone, city from `zone1970.tab` |
| Keyboard clock | `GetLocalTime` | UTC | partial | Local time on Linux |
| Reactive glow / key-press effects | Raw Input (read-only) | none | missing | evdev, read-only, never grabbed (`input` group, opt-in) |
| Mouse trail (paint, uncover, reveal, boost, screen colour) | `GetCursorPos` + `GetPixel` | none | missing | X11 `QueryPointer` / `GetImage`; Wayland: relative motion added up (approximate, no colour) |
| Screen mirror | DXGI Desktop Duplication / GDI | none | missing | X11 `GetImage` rows; Wayland: ScreenCast portal + PipeWire where built, else a clear message |
| Power rules for lighting (sleep, lid, display, Energy Saver) | `WM_POWERBROADCAST` | none | missing | Poll resume (boot vs monotonic clock), lid (`/proc/acpi/button`), panel (DRM `dpms`) |
| Daily log | `%APPDATA%\Alien Cockpit OSS\logs` | `~/.config/Alien Cockpit OSS/logs`, UTC dates | partial | XDG: `$XDG_STATE_HOME/alien-cockpit/logs`, local dates |
| Settings | `%APPDATA%\Alien Cockpit OSS\settings.json` | `~/.config/Alien Cockpit OSS/settings.json` | partial | XDG: `$XDG_CONFIG_HOME/alien-cockpit/settings.json` |
| Crash recovery of raised fans | `raised.json` next to settings | same | partial | `$XDG_STATE_HOME/alien-cockpit/raised.json` |
| Start at sign-in | Task Scheduler task | "Windows only" | missing | XDG autostart entry |
| Elevation prompt | UAC relaunch | — | n/a | Not needed: readings need no root; changes come from the udev rule |
| App: builds and runs | WebView2 | does not compile (WMI, PDH, pipe client used unconditionally) | missing | Platform module for direct firmware access, Linux counters, cfg gates |
| App: tray icon | Tauri tray | — | missing | Same Tauri tray (libayatana-appindicator on Linux) |
| App: hardware service | named-pipe service | — | n/a | Linux reads sysfs as any user; no service needed |
| Packaging | `tauri build --no-bundle` (exe) | none | missing | .deb (with `cockpit`, udev rule, tmpfiles entry, group) and AppImage, built in a container |
| CLI `info`, `status`, `modes`, `mode`, `fans`, `fan`, `guard` | AWCC / service | `--backend linux` | done | Notes on what the kernel supports in `info` |
| CLI `clocks`, `health` | Windows | "Windows only", exit 2 | missing | Linux readers |
| CLI `drift`, `games`, `lighting show` | Windows | "Windows only", exit 2 | missing | Answer "none on Linux", exit 0 |
| CLI `lighting probe` and every write | Windows | exit 2 | missing | hidraw |
| CLI `lighting reactive`, `mouse`, `screen`, `live` | Windows | exit 2 (dry runs work) | missing | evdev, X11 / Wayland sources |
| CLI `log`, `settings`, `boost-key` | both | both | done | — |
| Tests without hardware | recorded AWCC capture | a hand-made sysfs tree in `linux.rs` | partial | Fixture trees (sysfs, hidraw descriptors, SMART log, journal lines) that run on Windows and Linux |
