//! The screen on a Wayland desktop, for the screen mirror: the XDG ScreenCast portal hands out one monitor as
//! a PipeWire stream (the desktop asks the person once; its restore token is kept, so later runs don't ask
//! again where the desktop supports that), and each frame is shrunk to [`GRAB_W`] x [`GRAB_H`] as it arrives.
//! Nothing is kept but the latest small picture. The cursor isn't asked for.
//!
//! Built only with the `wayland` feature (it links libpipewire); [`frame_to_grab`] is pure and always built.
//!
//! Portal API: <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html>.

use crate::screenmirror::{Grab, GRAB_H, GRAB_W};
use alienfx::Rgb;

/// The byte order of a 32-bit pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// B, G, R, x/A in memory (SPA BGRx / BGRA).
    Bgr,
    /// R, G, B, x/A in memory (SPA RGBx / RGBA).
    Rgb,
}

/// A frame of `w` x `h` 32-bit pixels, rows `stride` bytes apart, point-sampled at the centre of each of
/// [`GRAB_W`] x [`GRAB_H`] cells (9216 reads, whatever the screen's size).
pub fn frame_to_grab(bytes: &[u8], w: usize, h: usize, stride: usize, order: Order) -> Option<Grab> {
    if w == 0 || h == 0 || stride < w * 4 || bytes.len() < stride * (h - 1) + w * 4 {
        return None;
    }
    let mut px = Vec::with_capacity(GRAB_W * GRAB_H);
    for r in 0..GRAB_H {
        let y = (r * 2 + 1) * h / (GRAB_H * 2);
        for c in 0..GRAB_W {
            let x = (c * 2 + 1) * w / (GRAB_W * 2);
            let p = &bytes[y * stride + x * 4..y * stride + x * 4 + 4];
            px.push(match order {
                Order::Bgr => Rgb::new(p[2], p[1], p[0]),
                Order::Rgb => Rgb::new(p[0], p[1], p[2]),
            });
        }
    }
    Some(Grab { w: GRAB_W, h: GRAB_H, px })
}

#[cfg(all(target_os = "linux", feature = "wayland"))]
pub use portal::PortalScreen;

#[cfg(all(target_os = "linux", feature = "wayland"))]
mod portal {
    use super::{frame_to_grab, Order};
    use crate::screenmirror::{Grab, ScreenSource};
    use pipewire as pw;
    use pw::spa;
    use std::collections::HashMap;
    use std::os::fd::OwnedFd;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

    const DEST: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SCREENCAST: &str = "org.freedesktop.portal.ScreenCast";
    /// SourceType MONITOR, CursorMode HIDDEN, PersistMode "until revoked".
    const MONITOR: u32 = 1;
    const CURSOR_HIDDEN: u32 = 1;
    const PERSIST: u32 = 2;

    fn token_file() -> std::path::PathBuf {
        crate::paths::state_dir().join("screencast-token")
    }

    /// One portal request: calls `call` with a fresh handle token and waits for its Response.
    fn request(conn: &Connection, n: &mut u32, call: impl FnOnce(&str) -> zbus::Result<OwnedObjectPath>) -> Result<HashMap<String, OwnedValue>, String> {
        *n += 1;
        let token = format!("alien_cockpit_{}_{n}", std::process::id());
        let sender = conn.unique_name().ok_or("no D-Bus name")?.trim_start_matches(':').replace('.', "_");
        let path = format!("{PATH}/request/{sender}/{token}");
        let req = Proxy::new(conn, DEST, path.as_str(), "org.freedesktop.portal.Request").map_err(|e| e.to_string())?;
        // Subscribed before the call, so the answer can't come first.
        let mut answers = req.receive_signal("Response").map_err(|e| e.to_string())?;
        call(&token).map_err(|e| format!("the ScreenCast portal: {e}"))?;
        let msg = answers.next().ok_or("the ScreenCast portal didn't answer")?;
        let (code, results): (u32, HashMap<String, OwnedValue>) = msg.body().deserialize().map_err(|e| e.to_string())?;
        match code {
            0 => Ok(results),
            1 => Err("screen sharing was declined, so the mirror can't see the screen".into()),
            _ => Err("the desktop ended the screen-sharing request".into()),
        }
    }

    /// The portal handshake: a session with one monitor, its PipeWire node and a connection to PipeWire.
    fn start() -> Result<(OwnedFd, u32, Connection), String> {
        let conn = Connection::session().map_err(|e| format!("no D-Bus session: {e}"))?;
        let sc = Proxy::new(&conn, DEST, PATH, SCREENCAST).map_err(|e| e.to_string())?;
        let mut n = 0;
        let r = request(&conn, &mut n, |t| {
            let opts: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(t)), ("session_handle_token", Value::from("alien_cockpit"))]);
            sc.call("CreateSession", &(opts,))
        })?;
        let session: String = r.get("session_handle").and_then(|v| String::try_from(v.clone()).ok()).ok_or("the portal gave no session")?;
        let session = ObjectPath::try_from(session.as_str()).map_err(|e| e.to_string())?.into_owned();
        let restore = std::fs::read_to_string(token_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        request(&conn, &mut n, |t| {
            let mut opts: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(t)), ("types", Value::from(MONITOR)), ("multiple", Value::from(false)), ("cursor_mode", Value::from(CURSOR_HIDDEN)), ("persist_mode", Value::from(PERSIST))]);
            if let Some(r) = &restore {
                opts.insert("restore_token", Value::from(r.as_str()));
            }
            sc.call("SelectSources", &(&session, opts))
        })?;
        let r = request(&conn, &mut n, |t| {
            let opts: HashMap<&str, Value> = HashMap::from([("handle_token", Value::from(t))]);
            sc.call("Start", &(&session, "", opts))
        })?;
        if let Some(tok) = r.get("restore_token").and_then(|v| String::try_from(v.clone()).ok()) {
            let f = token_file();
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, tok);
        }
        let streams: Vec<(u32, HashMap<String, OwnedValue>)> = r.get("streams").and_then(|v| v.try_clone().ok()).and_then(|v| v.try_into().ok()).ok_or("the portal gave no stream")?;
        let node = streams.first().map(|s| s.0).ok_or("the portal gave no stream")?;
        let fd: zbus::zvariant::OwnedFd = sc.call("OpenPipeWireRemote", &(&session, HashMap::<&str, Value>::new())).map_err(|e| format!("the ScreenCast portal: {e}"))?;
        Ok((fd.into(), node, conn))
    }

    /// The latest frame, shrunk; the PipeWire loop runs on its own thread until this is dropped.
    pub struct PortalScreen {
        latest: Arc<Mutex<Option<(Grab, (i32, i32))>>>,
        stop: Arc<AtomicBool>,
        _conn: Connection,
    }

    #[derive(Default)]
    struct Format {
        w: usize,
        h: usize,
        order: Option<Order>,
    }

    impl PortalScreen {
        pub fn open() -> Result<PortalScreen, String> {
            let (fd, node, conn) = start()?;
            let latest = Arc::new(Mutex::new(None));
            let stop = Arc::new(AtomicBool::new(false));
            let (l2, s2) = (latest.clone(), stop.clone());
            let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
            std::thread::spawn(move || {
                if let Err(e) = run(fd, node, l2, s2, &tx) {
                    let _ = tx.send(Err(e));
                }
            });
            match rx.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(Ok(())) => Ok(PortalScreen { latest, stop, _conn: conn }),
                Ok(Err(e)) => Err(e),
                Err(_) => Err("PipeWire didn't start the screen stream".into()),
            }
        }
    }

    impl Drop for PortalScreen {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    impl ScreenSource for PortalScreen {
        fn kind(&self) -> &'static str {
            "the ScreenCast portal (PipeWire)"
        }
        fn size(&mut self) -> (i32, i32) {
            self.latest.lock().unwrap().as_ref().map_or((0, 0), |(_, s)| *s)
        }
        fn grab(&mut self) -> Option<Grab> {
            self.latest.lock().unwrap().as_ref().map(|(g, _)| g.clone())
        }
    }

    fn run(fd: OwnedFd, node: u32, latest: Arc<Mutex<Option<(Grab, (i32, i32))>>>, stop: Arc<AtomicBool>, started: &std::sync::mpsc::Sender<Result<(), String>>) -> Result<(), String> {
        let err = |e: pw::Error| e.to_string();
        pw::init();
        let mainloop = pw::main_loop::MainLoop::new(None).map_err(err)?;
        let context = pw::context::Context::new(&mainloop).map_err(err)?;
        let core = context.connect_fd(fd, None).map_err(err)?;
        let stream = pw::stream::Stream::new(
            &core,
            "alien-cockpit-screen-mirror",
            pw::properties::properties! {
                *pw::keys::MEDIA_TYPE => "Video",
                *pw::keys::MEDIA_CATEGORY => "Capture",
                *pw::keys::MEDIA_ROLE => "Screen",
            },
        )
        .map_err(err)?;
        let _listener = stream
            .add_local_listener_with_user_data(Format::default())
            .param_changed(|_, f, id, param| {
                let Some(param) = param else { return };
                if id != spa::param::ParamType::Format.as_raw() {
                    return;
                }
                let mut info = spa::param::video::VideoInfoRaw::default();
                if info.parse(param).is_ok() {
                    f.w = info.size().width as usize;
                    f.h = info.size().height as usize;
                    f.order = match info.format() {
                        spa::param::video::VideoFormat::BGRx | spa::param::video::VideoFormat::BGRA => Some(Order::Bgr),
                        spa::param::video::VideoFormat::RGBx | spa::param::video::VideoFormat::RGBA => Some(Order::Rgb),
                        _ => None,
                    };
                }
            })
            .process(move |stream, f| {
                let Some(mut buffer) = stream.dequeue_buffer() else { return };
                let Some(order) = f.order else { return };
                let datas = buffer.datas_mut();
                let Some(d) = datas.first_mut() else { return };
                let (offset, stride) = (d.chunk().offset() as usize, d.chunk().stride().max(0) as usize);
                let stride = if stride == 0 { f.w * 4 } else { stride };
                if let Some(bytes) = d.data() {
                    if let Some(g) = bytes.get(offset..).and_then(|b| frame_to_grab(b, f.w, f.h, stride, order)) {
                        *latest.lock().unwrap() = Some((g, (f.w as i32, f.h as i32)));
                    }
                }
            })
            .register()
            .map_err(err)?;
        let obj = spa::pod::object!(
            spa::utils::SpaTypes::ObjectParamFormat,
            spa::param::ParamType::EnumFormat,
            spa::pod::property!(spa::param::format::FormatProperties::MediaType, Id, spa::param::format::MediaType::Video),
            spa::pod::property!(spa::param::format::FormatProperties::MediaSubtype, Id, spa::param::format::MediaSubtype::Raw),
            spa::pod::property!(
                spa::param::format::FormatProperties::VideoFormat,
                Choice,
                Enum,
                Id,
                spa::param::video::VideoFormat::BGRx,
                spa::param::video::VideoFormat::BGRx,
                spa::param::video::VideoFormat::BGRA,
                spa::param::video::VideoFormat::RGBx,
                spa::param::video::VideoFormat::RGBA
            ),
            spa::pod::property!(
                spa::param::format::FormatProperties::VideoSize,
                Choice,
                Range,
                Rectangle,
                spa::utils::Rectangle { width: 1920, height: 1080 },
                spa::utils::Rectangle { width: 1, height: 1 },
                spa::utils::Rectangle { width: 8192, height: 8192 }
            ),
            // Few frames: the mirror writes 8 a second by default.
            spa::pod::property!(
                spa::param::format::FormatProperties::VideoFramerate,
                Choice,
                Range,
                Fraction,
                spa::utils::Fraction { num: 10, denom: 1 },
                spa::utils::Fraction { num: 0, denom: 1 },
                spa::utils::Fraction { num: 30, denom: 1 }
            ),
        );
        let bytes: Vec<u8> = spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &spa::pod::Value::Object(obj)).map_err(|e| format!("{e:?}"))?.0.into_inner();
        let mut params = [spa::pod::Pod::from_bytes(&bytes).ok_or("the stream format didn't serialize")?];
        stream.connect(spa::utils::Direction::Input, Some(node), pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS, &mut params).map_err(err)?;
        let _ = started.send(Ok(()));
        // Look at the stop flag twice a second; quit the loop when the screen source is dropped.
        let ml = mainloop.clone();
        let timer = mainloop.loop_().add_timer(move |_| {
            if stop.load(Ordering::SeqCst) {
                ml.quit();
            }
        });
        let half = std::time::Duration::from_millis(500);
        let _ = timer.update_timer(Some(half), Some(half));
        mainloop.run();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_sampled_at_cell_centres_in_either_byte_order() {
        // 256 x 144, stride padded to 1040 bytes; the left half red, the right half blue (BGRx).
        let (w, h, stride) = (256usize, 144usize, 1040usize);
        let mut bytes = vec![0u8; stride * h];
        for y in 0..h {
            for x in 0..w {
                let p = &mut bytes[y * stride + x * 4..y * stride + x * 4 + 4];
                p.copy_from_slice(if x < w / 2 { &[0, 0, 255, 0] } else { &[255, 0, 0, 0] });
            }
        }
        let g = frame_to_grab(&bytes, w, h, stride, Order::Bgr).unwrap();
        assert_eq!((g.w, g.h, g.px.len()), (GRAB_W, GRAB_H, GRAB_W * GRAB_H));
        assert_eq!((g.px[0], g.px[GRAB_W - 1]), (Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)));
        let g = frame_to_grab(&bytes, w, h, stride, Order::Rgb).unwrap();
        assert_eq!(g.px[0], Rgb::new(0, 0, 255), "the same bytes read as RGBx");
        assert!(frame_to_grab(&bytes[..100], w, h, stride, Order::Bgr).is_none(), "a short buffer");
        assert!(frame_to_grab(&bytes, w, h, 10, Order::Bgr).is_none(), "a stride shorter than a row");
    }
}
