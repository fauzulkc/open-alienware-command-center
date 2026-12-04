//! The pointer and the screen on an X11 desktop, for mouse paint and the screen mirror: what GDI and
//! `GetCursorPos` give the Windows build. Read-only: `QueryPointer` and `GetImage` on the root window (every
//! monitor), nothing kept.
//!
//! The screen is read as [`GRAB_H`] one-pixel rows, sent together and answered together, each averaged into
//! [`GRAB_W`] columns: about 1 MB a frame on a 4K desktop instead of the 33 MB of a full grab.
//!
//! On a Wayland desktop the X server is Xwayland, whose root window doesn't hold the other programs'
//! windows, so these are used only when the session is X11 ([`session`]); Wayland has its own paths.

use crate::mousepaint::{PointerSource, Screen};
use crate::screenmirror::{Grab, ScreenSource, GRAB_H, GRAB_W};
use alienfx::Rgb;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder, Window};
use x11rb::rust_connection::RustConnection;

/// The desktop session, from the environment the session manager sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    X11,
    Wayland,
    /// No graphical session (a text console, SSH, a service).
    None,
}

/// Which session this process runs in: `XDG_SESSION_TYPE`, else `WAYLAND_DISPLAY` / `DISPLAY`.
pub fn session_from(session_type: Option<&str>, wayland_display: Option<&str>, display: Option<&str>) -> Session {
    match session_type {
        Some("wayland") => return Session::Wayland,
        Some("x11") => return Session::X11,
        _ => {}
    }
    if wayland_display.is_some_and(|v| !v.is_empty()) {
        Session::Wayland
    } else if display.is_some_and(|v| !v.is_empty()) {
        Session::X11
    } else {
        Session::None
    }
}

pub fn session() -> Session {
    let var = |k: &str| std::env::var(k).ok();
    session_from(var("XDG_SESSION_TYPE").as_deref(), var("WAYLAND_DISPLAY").as_deref(), var("DISPLAY").as_deref())
}

/// A connection to the X server and its root window.
pub struct X11 {
    conn: RustConnection,
    root: Window,
    w: u16,
    h: u16,
    lsb_first: bool,
}

impl X11 {
    pub fn open() -> Result<X11, String> {
        let (conn, n) = x11rb::connect(None).map_err(|e| format!("the X server can't be reached ({e})"))?;
        let (root, w, h, depth) = {
            let s = &conn.setup().roots[n];
            (s.root, s.width_in_pixels, s.height_in_pixels, s.root_depth)
        };
        let bpp = conn.setup().pixmap_formats.iter().find(|f| f.depth == depth).map(|f| f.bits_per_pixel).unwrap_or(0);
        if bpp != 32 {
            return Err(format!("the X screen uses {bpp} bits a pixel; only 32 is read"));
        }
        let lsb_first = conn.setup().image_byte_order == ImageOrder::LSB_FIRST;
        Ok(X11 { conn, root, w, h, lsb_first })
    }

    fn rgb(&self, p: &[u8]) -> Rgb {
        if self.lsb_first {
            Rgb::new(p[2], p[1], p[0])
        } else {
            Rgb::new(p[1], p[2], p[3])
        }
    }
}

/// The pointer on X11.
pub struct X11Pointer(X11);

impl X11Pointer {
    pub fn open() -> Result<X11Pointer, String> {
        X11::open().map(X11Pointer)
    }
}

impl PointerSource for X11Pointer {
    fn screen(&mut self) -> Screen {
        Screen { x: 0, y: 0, w: self.0.w as i32, h: self.0.h as i32 }
    }

    fn position(&mut self) -> Option<(i32, i32)> {
        let r = self.0.conn.query_pointer(self.0.root).ok()?.reply().ok()?;
        r.same_screen.then_some((r.root_x as i32, r.root_y as i32))
    }

    fn color_at(&mut self, x: i32, y: i32) -> Option<Rgb> {
        let img = self.0.conn.get_image(ImageFormat::Z_PIXMAP, self.0.root, x as i16, y as i16, 1, 1, !0).ok()?.reply().ok()?;
        (img.data.len() >= 4).then(|| self.0.rgb(&img.data[..4]))
    }
}

/// The screen on X11.
pub struct X11Screen(X11);

impl X11Screen {
    pub fn open() -> Result<X11Screen, String> {
        X11::open().map(X11Screen)
    }
}

/// Averages each of `GRAB_W` equal spans of one row of 32-bit pixels.
pub fn row_to_grab(row: &[u8], to_rgb: &dyn Fn(&[u8]) -> Rgb) -> Vec<Rgb> {
    let px = row.len() / 4;
    (0..GRAB_W)
        .map(|c| {
            let (a, b) = (c * px / GRAB_W, ((c + 1) * px / GRAB_W).max(c * px / GRAB_W + 1).min(px));
            let mut sum = [0u32; 3];
            for p in a..b {
                let c = to_rgb(&row[p * 4..p * 4 + 4]);
                sum[0] += c.r as u32;
                sum[1] += c.g as u32;
                sum[2] += c.b as u32;
            }
            let n = (b - a).max(1) as u32;
            Rgb::new((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8)
        })
        .collect()
}

impl ScreenSource for X11Screen {
    fn kind(&self) -> &'static str {
        "X11 (GetImage rows)"
    }

    fn size(&mut self) -> (i32, i32) {
        (self.0.w as i32, self.0.h as i32)
    }

    fn grab(&mut self) -> Option<Grab> {
        let (w, h) = (self.0.w, self.0.h);
        // Every row asked for first, then the answers read: one round trip's wait, not 72.
        let cookies: Vec<_> = (0..GRAB_H).map(|r| self.0.conn.get_image(ImageFormat::Z_PIXMAP, self.0.root, 0, ((r as u32 * 2 + 1) * h as u32 / (GRAB_H as u32 * 2)) as i16, w, 1, !0)).collect::<Result<_, _>>().ok()?;
        let mut px = Vec::with_capacity(GRAB_W * GRAB_H);
        for c in cookies {
            let img = c.reply().ok()?;
            px.extend(row_to_grab(&img.data, &|p| self.0.rgb(p)));
        }
        Some(Grab { w: GRAB_W, h: GRAB_H, px })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_is_read_from_the_environment() {
        assert_eq!(session_from(Some("wayland"), None, Some(":0")), Session::Wayland);
        assert_eq!(session_from(Some("x11"), Some("wayland-0"), Some(":0")), Session::X11);
        assert_eq!(session_from(None, Some("wayland-0"), Some(":0")), Session::Wayland, "Xwayland's DISPLAY doesn't make it X11");
        assert_eq!(session_from(Some("tty"), None, Some(":1")), Session::X11);
        assert_eq!(session_from(None, None, None), Session::None);
    }

    /// Against a real X server (run under Xvfb with `xsetroot -solid '#ff8000'`, then `cargo test -p
    /// cockpit-core x11 -- --ignored`). Read-only. `COCKPIT_X11_POINTER=x,y` checks the pointer where a tool put
    /// it.
    #[test]
    #[ignore = "needs an X server: run under Xvfb"]
    fn a_real_x_server_gives_the_pointer_and_the_screen() {
        let mut p = X11Pointer::open().expect("DISPLAY points at an X server");
        let s = p.screen();
        assert!(s.w > 0 && s.h > 0);
        let (x, y) = p.position().expect("the pointer is on this screen");
        assert!((0..s.w).contains(&x) && (0..s.h).contains(&y), "({x}, {y}) on {s:?}");
        if let Some((ex, ey)) = std::env::var("COCKPIT_X11_POINTER").ok().and_then(|v| v.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))) {
            assert_eq!((x, y), (ex, ey), "where the tool put it");
        }
        assert_eq!(p.color_at(5, 5), Some(Rgb::new(255, 128, 0)), "the root's solid colour");
        let mut scr = X11Screen::open().unwrap();
        let g = scr.grab().unwrap();
        assert_eq!(g.px.len(), GRAB_W * GRAB_H);
        assert!(g.px.iter().all(|c| *c == Rgb::new(255, 128, 0)), "{:?}", &g.px[..4]);
    }

    #[test]
    fn a_row_is_averaged_into_columns() {
        // 256 BGRX pixels: the left half red, the right half blue.
        let row: Vec<u8> = (0..256).flat_map(|i| if i < 128 { [0, 0, 255, 0] } else { [255, 0, 0, 0] }).collect();
        let g = row_to_grab(&row, &|p| Rgb::new(p[2], p[1], p[0]));
        assert_eq!(g.len(), GRAB_W);
        assert_eq!((g[0], g[63], g[64], g[127]), (Rgb::new(255, 0, 0), Rgb::new(255, 0, 0), Rgb::new(0, 0, 255), Rgb::new(0, 0, 255)));
        assert_eq!(row_to_grab(&[], &|_| Rgb::new(1, 1, 1)).len(), GRAB_W, "an empty answer still fills the row (black)");
    }
}
