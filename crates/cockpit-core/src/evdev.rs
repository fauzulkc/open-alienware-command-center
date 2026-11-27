//! Key-downs and pointer motion on Linux, read-only, from the kernel's input devices (`/dev/input/event*`):
//! what Raw Input gives the Windows build ([`crate::keyinput`]).
//!
//! - **Read-only.** The devices are opened for reading only and never grabbed (`EVIOCGRAB` is never called),
//!   so every key and every motion still reaches the desktop untouched; nothing is injected or remapped (a
//!   Right Ctrl remapped to Tab keeps working). Key-ups and auto-repeats are dropped. Nothing is logged or
//!   stored: a key-down becomes an LED id for the glow, as on Windows.
//! - **Access.** The event devices belong to root and the `input` group. Reading them is opt-in: a person
//!   who wants the key-press effects or the boost key adds themself to `input` (the README says so, and why);
//!   without it these features say they can't hear keys and everything else works.
//! - **Keys** are mapped to the PS/2 set-1 codes the Windows table uses ([`to_scancode`]): Linux's key codes
//!   1-88 are the set-1 make codes, and the extended keys (E0) have codes of their own. The boost key (Fn+F1,
//!   set-1 0x68 on Windows) arrives as `KEY_F17` from a USB keyboard (HID usage F17 = set-1 0x68) or as
//!   `MSC_SCAN 0x68` from a PS/2 one; both count. Not yet confirmed on the x17 R2 under Linux.
//! - **Pointer** (Wayland only: there is no global pointer position on Wayland): relative mouse motion and
//!   touchpad finger motion, added up onto a virtual 16:9 screen ([`DeadReckoning`]). It follows the real
//!   pointer roughly (no acceleration curve) and re-aligns at the screen's edges. On X11 the real position
//!   is read instead ([`crate::x11`]).

use std::path::{Path, PathBuf};

pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_REL: u16 = 0x02;
pub const EV_ABS: u16 = 0x03;
pub const EV_MSC: u16 = 0x04;
pub const EV_REP: u16 = 0x14;
pub const MSC_SCAN: u16 = 0x04;
pub const REL_X: u16 = 0x00;
pub const REL_Y: u16 = 0x01;
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const KEY_A: u16 = 30;
pub const KEY_Z: u16 = 44;
pub const KEY_F17: u16 = 187;
pub const BTN_TOUCH: u16 = 0x14a;
pub const BTN_TOOL_FINGER: u16 = 0x145;

/// What kind of input device this is, by its capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyboard,
    Mouse,
    Touchpad,
}

/// Whether bit `bit` is set in a sysfs capability bitmap ("120013" or "1 0 0 0 ffefffdfffcfffff ...": words of
/// the machine's `long`, most significant first).
pub fn bit_set(bitmap: &str, bit: u16) -> bool {
    // The kernel's `long` is the pointer size on Linux (64 bits on x86-64).
    let word_bits = usize::BITS as u16;
    let words: Vec<&str> = bitmap.split_whitespace().rev().collect();
    words.get((bit / word_bits) as usize).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (bit % word_bits) & 1 == 1)
}

/// The kinds a device's capabilities (`ev`, `key`, `rel`, `abs` bitmaps) make it.
pub fn kinds(ev: &str, key: &str, rel: &str, abs: &str) -> Vec<Kind> {
    let mut out = Vec::new();
    if bit_set(ev, EV_KEY) && bit_set(ev, EV_REP) && bit_set(key, KEY_A) && bit_set(key, KEY_Z) {
        out.push(Kind::Keyboard);
    }
    if bit_set(ev, EV_REL) && bit_set(rel, REL_X) && bit_set(rel, REL_Y) {
        out.push(Kind::Mouse);
    }
    if bit_set(ev, EV_ABS) && bit_set(abs, ABS_X) && bit_set(abs, ABS_Y) && bit_set(key, BTN_TOOL_FINGER) {
        out.push(Kind::Touchpad);
    }
    out
}

/// Every event device under `root` of one of `wanted`'s kinds: (its `/dev/input/eventN` node, its kind).
pub fn devices(root: &Path, wanted: &[Kind]) -> Vec<(PathBuf, Kind)> {
    let mut out = Vec::new();
    let mut nodes: Vec<(u32, PathBuf)> = std::fs::read_dir(root.join("sys/class/input")).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("event")?.parse().ok()?, e.path()))).collect();
    nodes.sort();
    for (n, dir) in nodes {
        let cap = |c: &str| std::fs::read_to_string(dir.join("device/capabilities").join(c)).unwrap_or_default();
        for k in kinds(&cap("ev"), &cap("key"), &cap("rel"), &cap("abs")) {
            if wanted.contains(&k) {
                out.push((root.join(format!("dev/input/event{n}")), k));
                break;
            }
        }
    }
    out
}

/// A Linux key code as the set-1 (make code, Raw Input flags) the Windows table ([`crate::keyinput::led_for`])
/// takes: codes 1-88 are the set-1 codes themselves; the extended keys carry `RI_KEY_E0` (Pause `RI_KEY_E1`).
pub fn to_scancode(code: u16) -> Option<(u16, u16)> {
    use crate::keyinput::{RI_KEY_E0, RI_KEY_E1};
    Some(match code {
        1..=88 => (code, 0),
        KEY_F17 => (crate::boostkey::SCANCODE, 0),
        96 => (0x1C, RI_KEY_E0),  // keypad Enter
        97 => (0x1D, RI_KEY_E0),  // Right Ctrl
        98 => (0x35, RI_KEY_E0),  // keypad /
        99 => (0x37, RI_KEY_E0),  // Print Screen (SysRq)
        100 => (0x38, RI_KEY_E0), // Right Alt
        102 => (0x47, RI_KEY_E0), // Home
        103 => (0x48, RI_KEY_E0), // Up
        104 => (0x49, RI_KEY_E0), // Page Up
        105 => (0x4B, RI_KEY_E0), // Left
        106 => (0x4D, RI_KEY_E0), // Right
        107 => (0x4F, RI_KEY_E0), // End
        108 => (0x50, RI_KEY_E0), // Down
        109 => (0x51, RI_KEY_E0), // Page Down
        110 => (0x52, RI_KEY_E0), // Insert
        111 => (0x53, RI_KEY_E0), // Delete
        119 => (0x1D, RI_KEY_E1), // Pause
        125 => (0x5B, RI_KEY_E0), // Left Meta (Windows)
        126 => (0x5C, RI_KEY_E0), // Right Meta
        127 => (0x5D, RI_KEY_E0), // Menu
        _ => return None,
    })
}

/// One `struct input_event`, without its time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: i32,
}

/// Key-downs (as set-1 codes) from a device's events: `EV_KEY` value 1 (not 0, a release, nor 2, a repeat),
/// and a PS/2 keyboard's `MSC_SCAN 0x68` (the boost key, which may have no key code).
pub fn key_downs(events: &[Event]) -> Vec<(u16, u16)> {
    let mut out = Vec::new();
    let mut frame_has_key = false;
    let mut scan_68 = false;
    for e in events {
        match (e.kind, e.code) {
            (EV_KEY, code) if e.value == 1 => {
                frame_has_key = true;
                out.extend(to_scancode(code));
            }
            (EV_KEY, _) => frame_has_key = true,
            (EV_MSC, MSC_SCAN) if e.value == crate::boostkey::SCANCODE as i32 => scan_68 = true,
            (EV_SYN, _) => {
                // A scan code with no key event in its frame: a key the keyboard driver has no code for.
                if scan_68 && !frame_has_key {
                    out.push((crate::boostkey::SCANCODE, 0));
                }
                frame_has_key = false;
                scan_68 = false;
            }
            _ => {}
        }
    }
    out
}

/// A pointer position made up from motion: relative mouse motion 1:1 in virtual pixels, touchpad finger
/// motion scaled from the pad's range to a third of the screen per full swipe, clamped to the screen.
#[derive(Debug, Clone)]
pub struct DeadReckoning {
    pub w: i32,
    pub h: i32,
    pub x: f64,
    pub y: f64,
    /// Touchpad axis ranges (`EVIOCGABS`), and the last finger position while it touches.
    pub pad_range: (i32, i32),
    last_pad: (Option<i32>, Option<i32>),
}

impl DeadReckoning {
    pub fn new(w: i32, h: i32) -> Self {
        DeadReckoning { w, h, x: w as f64 / 2.0, y: h as f64 / 2.0, pad_range: (1_000, 1_000), last_pad: (None, None) }
    }

    pub fn feed(&mut self, kind: Kind, e: Event) {
        match (kind, e.kind, e.code) {
            (Kind::Mouse, EV_REL, REL_X) => self.x += e.value as f64,
            (Kind::Mouse, EV_REL, REL_Y) => self.y += e.value as f64,
            (Kind::Touchpad, EV_ABS, ABS_X) => {
                if let Some(p) = self.last_pad.0 {
                    self.x += (e.value - p) as f64 / self.pad_range.0.max(1) as f64 * self.w as f64 * 1.5;
                }
                self.last_pad.0 = Some(e.value);
            }
            (Kind::Touchpad, EV_ABS, ABS_Y) => {
                if let Some(p) = self.last_pad.1 {
                    self.y += (e.value - p) as f64 / self.pad_range.1.max(1) as f64 * self.h as f64 * 1.5;
                }
                self.last_pad.1 = Some(e.value);
            }
            (Kind::Touchpad, EV_KEY, BTN_TOUCH) if e.value == 0 => self.last_pad = (None, None),
            _ => {}
        }
        self.x = self.x.clamp(0.0, (self.w - 1) as f64);
        self.y = self.y.clamp(0.0, (self.h - 1) as f64);
    }

    pub fn position(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }
}

/// The open devices and the reading (Linux).
#[cfg(target_os = "linux")]
pub mod sys {
    use super::{devices, Event, Kind};
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    /// Why key presses can't be read here.
    pub const NO_ACCESS: &str = "key presses and pointer motion can't be read: /dev/input/event* belong to the input group (join it, then sign in again). Alien Cockpit only ever reads them; it never grabs or injects input";

    pub struct Devices {
        open: Vec<(File, Kind)>,
    }

    impl Devices {
        /// Every device of `wanted`'s kinds this user may read; `Err` when there are some but none is readable.
        pub fn open(wanted: &[Kind]) -> Result<Devices, String> {
            let found = devices(Path::new("/"), wanted);
            if found.is_empty() {
                return Err(format!("no {} among the input devices", wanted.iter().map(|k| format!("{k:?}").to_lowercase()).collect::<Vec<_>>().join(" or ")));
            }
            // Read-only and non-blocking; never EVIOCGRAB.
            let open: Vec<(File, Kind)> = found.into_iter().filter_map(|(p, k)| std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(p).ok().map(|f| (f, k))).collect();
            if open.is_empty() {
                return Err(NO_ACCESS.into());
            }
            Ok(Devices { open })
        }

        /// A touchpad's X and Y ranges (`EVIOCGABS`), when there is one.
        pub fn pad_range(&self) -> Option<(i32, i32)> {
            let (f, _) = self.open.iter().find(|(_, k)| *k == Kind::Touchpad)?;
            let range = |axis: u64| {
                let mut info = [0i32; 6];
                // _IOR('E', 0x40 + axis, struct input_absinfo) (24 bytes).
                let req = (2u64 << 30) | (24 << 16) | ((b'E' as u64) << 8) | (0x40 + axis);
                // SAFETY: a valid fd; `info` is a 24-byte input_absinfo.
                let r = unsafe { libc::ioctl(f.as_raw_fd(), req as _, info.as_mut_ptr()) };
                (r >= 0).then(|| info[2] - info[1])
            };
            Some((range(0)?, range(1)?))
        }

        /// Waits up to `timeout_ms` for input, then returns every event read, per device kind.
        pub fn read(&mut self, timeout_ms: i32) -> Vec<(Kind, Vec<Event>)> {
            let mut fds: Vec<libc::pollfd> = self.open.iter().map(|(f, _)| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
            // SAFETY: `fds` is a valid array of pollfd for its length.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout_ms) };
            let mut out = Vec::new();
            if n <= 0 {
                return out;
            }
            let size = std::mem::size_of::<libc::input_event>();
            let mut gone = Vec::new();
            for (i, (f, kind)) in self.open.iter_mut().enumerate() {
                if fds[i].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                    gone.push(i);
                    continue;
                }
                if fds[i].revents & libc::POLLIN == 0 {
                    continue;
                }
                let mut buf = vec![0u8; size * 64];
                let mut events = Vec::new();
                while let Ok(got) = f.read(&mut buf) {
                    if got == 0 {
                        break;
                    }
                    for chunk in buf[..got].chunks_exact(size) {
                        // SAFETY: `chunk` is exactly one input_event as the kernel wrote it.
                        let ev: libc::input_event = unsafe { std::ptr::read_unaligned(chunk.as_ptr().cast()) };
                        events.push(Event { kind: ev.type_, code: ev.code, value: ev.value });
                    }
                }
                out.push((*kind, events));
            }
            for i in gone.into_iter().rev() {
                self.open.remove(i);
            }
            out
        }

        pub fn is_empty(&self) -> bool {
            self.open.is_empty()
        }
    }

    /// The pointer on Wayland, made up from mouse and touchpad motion ([`super::DeadReckoning`]) on a virtual
    /// 1920 x 1080 screen. No screen colour (Wayland doesn't give one pixel).
    pub struct EvdevPointer {
        devs: Devices,
        pos: super::DeadReckoning,
    }

    impl EvdevPointer {
        pub fn open() -> Result<EvdevPointer, String> {
            let devs = Devices::open(&[Kind::Mouse, Kind::Touchpad])?;
            let mut pos = super::DeadReckoning::new(1920, 1080);
            if let Some(r) = devs.pad_range() {
                pos.pad_range = r;
            }
            Ok(EvdevPointer { devs, pos })
        }
    }

    impl crate::mousepaint::PointerSource for EvdevPointer {
        fn screen(&mut self) -> crate::mousepaint::Screen {
            crate::mousepaint::Screen { x: 0, y: 0, w: self.pos.w, h: self.pos.h }
        }
        fn position(&mut self) -> Option<(i32, i32)> {
            for (kind, events) in self.devs.read(0) {
                for e in events {
                    self.pos.feed(kind, e);
                }
            }
            Some(self.pos.position())
        }
        fn color_at(&mut self, _x: i32, _y: i32) -> Option<alienfx::Rgb> {
            None
        }
    }

    /// Calls `on_down(make, flags)` for every key-down on any keyboard, forever (devices that appear later
    /// are picked up every 10 s). Read-only. `Err` only when no keyboard can be read at all at the start.
    pub fn listen(mut on_down: impl FnMut(u16, u16)) -> anyhow::Result<()> {
        let mut devs = Devices::open(&[Kind::Keyboard]).map_err(|e| anyhow::anyhow!(e))?;
        let mut rescan = std::time::Instant::now();
        loop {
            for (_, events) in devs.read(500) {
                for (make, flags) in super::key_downs(&events) {
                    on_down(make, flags);
                }
            }
            if rescan.elapsed() >= std::time::Duration::from_secs(10) || devs.is_empty() {
                rescan = std::time::Instant::now();
                if let Ok(d) = Devices::open(&[Kind::Keyboard]) {
                    devs = d;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyinput::{led_for, RI_KEY_E0};

    fn ev(kind: u16, code: u16, value: i32) -> Event {
        Event { kind, code, value }
    }

    #[test]
    fn capabilities_make_keyboards_mice_and_touchpads() {
        // An AT keyboard's capabilities as sysfs prints them (64-bit words): EV_SYN|KEY|MSC|LED|REP = 120013.
        let kb_key = "402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe";
        assert_eq!(kinds("120013", kb_key, "", ""), vec![Kind::Keyboard]);
        assert_eq!(kinds("17", "70000 0 0 0 0", "903", ""), vec![Kind::Mouse], "EV_REL with REL_X and REL_Y");
        assert_eq!(kinds("b", "e520 10000 0 0 0 0", "", "660800011000003"), vec![Kind::Touchpad]);
        assert_eq!(kinds("3", "4000 0 0 0 0", "", ""), vec![], "a power button");
        assert!(bit_set("120013", EV_REP) && !bit_set("120013", EV_REL));
    }

    #[test]
    fn linux_key_codes_light_the_same_leds_as_windows_scancodes() {
        let led = |code| to_scancode(code).and_then(|(m, f)| led_for(m, f));
        assert_eq!(led(1), Some(0), "Esc");
        assert_eq!(led(KEY_A), Some(62));
        assert_eq!(led(103), Some(114), "Up is an E0 key");
        assert_eq!(led(97), Some(112), "Right Ctrl");
        assert_eq!(led(119), Some(14), "Pause lights End (Fn+End)");
        assert_eq!(to_scancode(KEY_F17), Some((0x68, 0)), "the boost key from a USB keyboard");
        assert_eq!(to_scancode(72), Some((72, 0)), "keypad 8 is not Up");
        assert_eq!(to_scancode(103), Some((0x48, RI_KEY_E0)));
        assert_eq!(to_scancode(240), None);
    }

    #[test]
    fn only_key_downs_count_and_an_unmapped_scan_0x68_is_the_boost_key() {
        let events = [ev(EV_MSC, MSC_SCAN, 0x1e), ev(EV_KEY, KEY_A, 1), ev(EV_SYN, 0, 0), ev(EV_KEY, KEY_A, 2), ev(EV_SYN, 0, 0), ev(EV_MSC, MSC_SCAN, 0x1e), ev(EV_KEY, KEY_A, 0), ev(EV_SYN, 0, 0), ev(EV_MSC, MSC_SCAN, 0x68), ev(EV_SYN, 0, 0)];
        assert_eq!(key_downs(&events), vec![(30, 0), (0x68, 0)], "the press, not the repeat or the release; then the boost key");
        assert_eq!(key_downs(&[ev(EV_MSC, MSC_SCAN, 0x68), ev(EV_KEY, KEY_F17, 1), ev(EV_SYN, 0, 0)]), vec![(0x68, 0)], "mapped: counted once");
    }

    #[test]
    fn dead_reckoning_follows_motion_and_stops_at_the_edges() {
        let mut d = DeadReckoning::new(1920, 1080);
        d.feed(Kind::Mouse, ev(EV_REL, REL_X, 100));
        d.feed(Kind::Mouse, ev(EV_REL, REL_Y, -50));
        assert_eq!(d.position(), (1060, 490));
        d.feed(Kind::Mouse, ev(EV_REL, REL_X, 10_000));
        assert_eq!(d.position().0, 1919, "clamped: the edge re-aligns it with the real pointer");
        d.pad_range = (1_000, 1_000);
        d.feed(Kind::Touchpad, ev(EV_ABS, ABS_X, 500));
        d.feed(Kind::Touchpad, ev(EV_ABS, ABS_X, 400));
        assert_eq!(d.position().0, 1919 - 288, "a tenth of the pad moves 15 % of the screen");
        d.feed(Kind::Touchpad, ev(EV_KEY, BTN_TOUCH, 0));
        d.feed(Kind::Touchpad, ev(EV_ABS, ABS_X, 900));
        assert_eq!(d.position().0, 1631, "a new touch doesn't jump");
    }
}
