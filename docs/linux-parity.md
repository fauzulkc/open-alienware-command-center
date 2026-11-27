# Linux parity

Every feature the Windows build has, where it comes from on Windows and on Linux, and how far Linux is. The gap
map below was taken at commit `c144474` (2026-11-28), before the Linux work; the plan column is what closes
each gap.

Status: **done** (works on Linux as on Windows), **partial** (works, with a stated limit), **missing**.

## Gap map at the start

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
