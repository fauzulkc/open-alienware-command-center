//! What Alien Cockpit OSS (the Tauri app) and `cockpit` (the command line) share, so both run one copy:
//!
//! - [`settings`]: the person's choices, their validation, the file both read and write.
//! - [`modes`]: the emergency rule as the app runs it, the mode G-Mode was entered from, raised fans.
//! - [`log`]: the daily log (one JSON-lines file a day) and its cleanup.
//! - [`paths`]: where settings and logs live (Windows' AppData, Linux's XDG folders); [`localtime`]: the
//!   local clock and time zone off Windows.
//! - [`lighting`], [`games`]: AWCC's lighting database and game library, read-only (Windows).
//! - [`lightctl`]: keyboard lighting control: its settings, what a write sends, the power rules.
//! - [`daylight`]: day and night: the sun's position where you are, and the brightness it asks for.
//! - [`reactive`]: the reactive glow: keys warm up as they are pressed (model, delta frames, the runner).
//! - [`keyinput`]: key-downs to LED ids (pure) and the read-only Raw Input listener (Windows).
//! - [`boostkey`]: what a press of the boost key does with the current settings.
//! - [`autostart`]: the sign-in task; [`startmode`]: the thermal mode at sign-in and after sleep.
//! - [`readout`]: alert texts, fan zone names, percent of max.
//!
//! The hardware itself is behind `wiregent_hw::machine::Machine`.

pub mod autostart;
pub mod boostkey;
pub mod clock;
pub mod daylight;
pub mod games;
pub mod keyinput;
pub mod lightctl;
pub mod lighting;
pub mod live;
pub mod localtime;
pub mod mousepaint;
pub mod log;
pub mod modes;
pub mod paths;
pub mod powerwatch;
pub mod reactive;
pub mod readout;
pub mod screenmirror;
pub mod settings;
pub mod startmode;
pub mod wayland;
#[cfg(target_os = "linux")]
pub mod x11;
pub mod evdev;

pub use modes::{emergency_step, hottest, record_switch, route_for, Modes, Raised, EMERGENCY_HOLD};
pub use settings::{Effects, Settings, PROFILES};
