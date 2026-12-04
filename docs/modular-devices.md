# Modular devices: one core, a module per device, a build per machine

**Goal.** Anyone with any laptop can take Alien Cockpit, add (or pick) the modules for their machine, and get a
build that does exactly what their hardware can do, and nothing else. The universal features (readings, logs,
safety rules, day and night, the screen mirror, the CLI, the tray app) work the same on every build.

Status: design, 2026-12-04. Nothing below is built yet unless marked **today**.

## Where the code is today

The project is already split into crates, but each one assumes an Alienware x17 R2:

| Piece | Today | What's Alienware-only about it |
|---|---|---|
| `hw::Machine` trait | **today**: one trait, four backends (AWCC WMI, the service, Linux `alienware-wmi`, replay) | ids are AWCC's (`u8` profiles 0xA0…, fans 0x32…); the doc comment fixes them for every backend |
| `hw::control::VERIFIED` | **today**: `[("Alienware x17 R2", "1.32.0")]` | the write gate is a hard-coded list |
| `oem-alienware` | **today**: AWCC packing, allow-list, fault rules, emergency rule | the fault and emergency rules are universal but live in the vendor crate |
| `alienfx` | **today**: AlienFX v4/v5 over HID and hidraw, `x17.rs` key map | the key map is compiled in |
| `cockpit-core` | **today**: effects, settings, logs, day and night | depends on `oem-alienware` and `alienfx` directly |
| UI (`app/ui`) | **today** | 42 places use AWCC ids; seven files name the x17 |
| `hw-probe` | **today**: read-only probe of the AWCC firmware | Alienware only |

So the seams exist (`Machine`, `LightDevice`, `ScreenSource`, `PointerSource`); what's missing is a
vendor-neutral vocabulary, a way to describe a machine as data, a probe that works on any laptop, and a build
that includes only what a machine needs.

## The shape

```
            ┌──────────────────────────── universal core ─────────────────────────────┐
            │ readings model · safety rules (emergency, fan faults, rate limit, gates) │
            │ logs · settings · effects engine · day and night · CLI · tray app · UI   │
            └──────────────▲──────────────────────▲──────────────────────▲─────────────┘
                           │ Thermal              │ Lighting             │ Sensors
             ┌─────────────┴──────┐   ┌───────────┴────────┐   ┌─────────┴──────────┐
             │ alienware (WMI,    │   │ alienfx v4/v5      │   │ hwmon · NVML ·     │
             │ alienware-wmi)     │   │ (other protocols)  │   │ RAPL · PDH · SMART │
             │ legion · asus ·    │   │                    │   │ battery · journal  │
             │ msi-ec · omen …    │   │                    │   │                    │
             └────────────────────┘   └────────────────────┘   └────────────────────┘
                           ▲ chosen by a device descriptor, matched by the probe
```

### 1. A vendor-neutral vocabulary (core)

- **Profiles** by role, not by number: `quiet`, `balanced`, `performance`, `full_speed`, `battery`, `boost`
  (G-Mode, Legion's "custom", ASUS "turbo"), each with the vendor's own name for display. A module maps its
  ids (AWCC 0xA0, `platform_profile` strings, EC bytes) to roles.
- **Fans, sensors, zones** by stable string ids the module chooses (`cpu`, `gpu`, `cpu2`), with labels and a
  pairing (which fan cools which sensor) for the fan-fault rule.
- **Capabilities** as a list the module reports at run time: `read_temps`, `read_fans`, `set_profile`,
  `fan_boost(0..=100)`, `fan_curve`, `battery_limit`, `lighting(per_key | zones | single)`, `boost_key`.
  The UI and CLI show only what's listed. Nothing is greyed out "for another laptop".
- The fault rules, emergency rule, rate limit and read-back move from `oem-alienware` into the core, so every
  module gets them for free and can't skip them.

### 2. Modules (crates behind Cargo features)

| Kind | Trait | First modules | Next candidates |
|---|---|---|---|
| Thermal | `Thermal` (today's `Machine`, generalised) | `alienware-wmi` (Windows), `alienware-sysfs` (Linux) | `platform-profile` (any Linux laptop), `legion`, `asus-wmi`, `msi-ec`, `hp-omen` |
| Lighting | `Lighting` over `LightDevice` | `alienfx-v4`, `alienfx-v5` | `asus-aura`, `legion-4zone`, `openrgb` bridge |
| Sensors | `SensorSource` | hwmon, coretemp/k10temp, NVML, RAPL, PDH, battery, SMART, journal (all **today**, just not separated) | AMD GPU (amdgpu), Intel GPU |
| Platform | `ScreenSource`, `PointerSource`, `KeySource` | Windows, X11, Wayland (**today**) | macOS later, if anyone asks |

Every module is its own crate with a Cargo feature (`--features alienware,alienfx,nvml`). The default
feature set builds everything (the "universal" build); a machine's build turns on only its own.

### 3. Device descriptors (data, not code)

Most new models of a vendor that already has a module need no code, only a file:

```toml
# devices/alienware/x17-r2.toml
id = "alienware.x17-r2"
match = { vendor = "Alienware", product = "Alienware x17 R2", bios = ">=1.30.0" }
modules = ["alienware", "alienfx-v5", "nvml", "rapl"]
status = "verified"            # verified | community | untested
verified_by = ["probe 2026-10-07", "50 mode switches", "3 reboots"]

[thermal]
fans = [{ id = "cpu", awcc = 0x32 }, { id = "cpu2", awcc = 0x3B }, { id = "gpu", awcc = 0x33 }, { id = "gpu2", awcc = 0x3C }]
pairs = [["cpu", "cpu2"], ["gpu", "gpu2"]]
emergency_c = 98

[lighting]
layout = "x17-r2-perkey"       # key map file in devices/alienware/layouts/
```

- The verified-machine gate reads these files instead of `VERIFIED`. A machine is verified only by a
  descriptor whose `status = "verified"` and whose `match` fits model **and** BIOS.
- `community` and `untested` descriptors run **read-only** until the person runs the verification steps on
  their own machine (`cockpit verify`), which records the result locally. Writes never come from a match alone.
- Key layouts become data files, so a new keyboard is a layout file plus, at most, a protocol module.

### 4. The probe (any laptop, read-only)

`cockpit probe` (and the first start of the app) reads, and never writes:

- DMI: vendor, product, BIOS version; OS and kernel.
- Firmware interfaces present: WMI classes and GUIDs (Windows), `platform_profile` choices, vendor drivers
  loaded (`alienware-wmi`, `legion-laptop`, `asus-wmi`, `msi-ec`) (Linux).
- Sensors: hwmon chips, GPUs (NVML, amdgpu), RAPL, batteries, NVMe.
- HID devices: vendor and product ids, report descriptors (lighting controllers, boost key).

It writes a **probe report** (JSON, no serial numbers or user names) and answers one of three ways:

1. **Known machine**: names the descriptor, lists the modules, and says which build to get.
2. **Known parts, unknown machine**: the modules that fit (for example `platform-profile` + `nvml` + hwmon),
   offered read-only, plus a ready-made `community` descriptor to send in.
3. **Unknown**: the universal features only, and the report to attach to a "support my laptop" issue.

### 5. The bespoke build

- **From source:** `cockpit build --from probe.json` turns the report into a feature list and runs
  `cargo build` / `tauri build` with only those features. Same for the CLI alone.
- **Download:** CI builds one package per descriptor (plus the universal build) for Windows (.exe) and Linux
  (.deb, AppImage). The site's "Find your build" step takes a model, or a probe report, and links the right one.
- **Universal build:** every module, chosen at run time by the probe. Larger, the fallback, and what the demo
  uses.
- Per-machine builds are smaller and start faster, and they hold no code for hardware the machine doesn't
  have: fewer moving parts and nothing to misfire.

### 6. Safety, the same for everyone

- The core's gates run before any module call: capability declared, ids from the module's own discovery,
  ranges checked, rate limit, read-back. A module cannot reach the firmware without passing them.
- Each thermal module has an allow-list of the exact calls it may make (as `oem-alienware` does today); CI
  fails a module that calls anything outside it.
- Never a BIOS or EC firmware write; never a write on a model that is not verified on that machine.
- The emergency fan rule and the watchdog are core code, not per module.

### 7. Adding a device (the contributor path)

1. Run `cockpit probe`, attach the report to an issue.
2. If a module fits: add a descriptor (and a key layout for lighting). CI replays the probe report as a fixture.
3. If not: write a module crate implementing `Thermal` and/or `Lighting`, with its allow-list and a recorded
   capture for tests (the way `x17r2.tree` and the AWCC capture work today).
4. Mark it `community`. It becomes `verified` after the owner of that laptop runs `cockpit verify` and shares
   the result.

`docs/adding-a-device.md` will walk through this with the x17 R2 as the worked example.

## Build order

| Step | What | Done when |
|---|---|---|
| M1 | Vendor-neutral vocabulary in the core; `Machine` → `Thermal` with role-based profiles and string ids; rules out of `oem-alienware` | the x17 R2 works exactly as today on Windows and Linux; all tests green; UI has no AWCC ids |
| M2 | Device descriptors; `VERIFIED` replaced by `devices/`; key layouts as data | the x17 R2 is one descriptor; a test descriptor for a second model loads read-only |
| M3 | `cockpit probe` for any laptop + the three answers | probe reports from Windows, WSL and the fixtures; no personal data in them (test) |
| M4 | Cargo features per module; `cockpit build --from probe.json` | an x17 build without unused modules is measurably smaller; the universal build still passes everything |
| M5 | A second vendor: `platform-profile` (any Linux laptop with the kernel's class device), read and write behind verify | runs on a non-Alienware fixture; read-only until `cockpit verify` |
| M6 | CI matrix: one package per descriptor + universal; "Find your build" on the site | packages built in CI; **releases are signed and published only with the owner's yes** |
| M7 | `docs/adding-a-device.md`, issue template, descriptor schema check in CI | someone outside can add a descriptor without reading the core |

M1 and M2 are refactors with no visible change; they make everything after them possible. M5 is the first
time the project runs on a laptop that isn't an Alienware.

## Not doing

- Plugins downloaded at run time, or code from descriptors: modules are compiled in, descriptors are data only.
- Writing to machines that aren't verified on the person's own laptop.
- Firmware or BIOS updates of any kind.
