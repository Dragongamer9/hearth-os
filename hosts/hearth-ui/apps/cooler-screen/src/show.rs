//! `hearth-cooler-screen-app --show`: the user service (hearth-cooler-screen.service, made when you turn Hearth Cooler
//! Screen on) that puts the faces on the cooler's screen. Light (red flag 19): one picture a second (a GIF's own pace
//! only while it shows), drawn on the CPU into shared memory, nothing at all while the PC is locked and Turn off when
//! the PC sleeps or locks is on. It never takes the keyboard or the pointer.
//!
//! In Desktop Mode the screen is borrowed from labwc or Firebox (`borrow`; the owner, Dec 27, 2026: "have it where an
//! AIO screen can't be used by apps, mouse etc"): hearth-cooler-kms (with the Session part) asks for it and shows the
//! same picture file as in Game Mode, and the desktop doesn't have that screen any more. When it isn't lent, the picture
//! is a layer-shell surface on the cooler's screen only, far from the others, and the Screen page says so. Steam's Game Mode
//! (gamescope) drives one screen and turns the others off, so there the same picture goes to
//! $XDG_RUNTIME_DIR/hearth/cooler-frame, and Hearth's gamescope (hosts/gamescope-hearth, with the Session part) leases
//! the cooler's screen to hearth-cooler-kms, which shows it; without it the cooler's screen is dark in Game Mode and
//! the app says why.

use crate::conf::Conf;
use crate::data::{Data, Reader};
use crate::face::{self, Ctx};
use crate::warn::{Hot, Watch};
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Which face shows: a warning's Temperatures first, then While you play while a game runs, else the faces taking
/// turns (Now playing only while music plays, Ithil's room always or only when she's said something), `stay` seconds
/// each; Ithil's new words take over while her bubble shows.
/// Returns the face and the next one's (and in how many seconds it comes).
pub fn pick(c: &Conf, d: &Data, hot: bool, secs: u64) -> (String, Option<(String, u64)>) {
    if hot {
        return ("temps".into(), None);
    }
    if c.game && c.face_on("game") && d.game.is_some() {
        return ("game".into(), None);
    }
    // Ithil has news: she turns and tells you, for as long as her bubble shows
    if c.face_on("ithil") && crate::room::says_now(c, d) {
        return ("ithil".into(), None);
    }
    let list: Vec<&String> = c
        .order
        .iter()
        .filter(|f| c.face_on(f))
        .filter(|f| match f.as_str() {
            "music" => d.song.is_some(),
            // Show her room: she's always there, else only when she has something to say
            "ithil" => c.ithil_room || d.ithil.is_some(),
            _ => true,
        })
        .collect();
    if list.is_empty() {
        return ("temps".into(), None);
    }
    let stay = c.stay.max(1);
    let i = ((secs / stay) as usize) % list.len();
    let next = (list.len() > 1).then(|| (list[(i + 1) % list.len()].clone(), stay - secs % stay));
    (list[i].clone(), next)
}

pub fn status_file() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hearth/cooler-screen.json")
}
/// The latest picture, for Hearth's gamescope in Game Mode: 640 x 480 BGRA (what a DRM screen takes), replaced at once.
pub fn frame_file() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("hearth/cooler-frame")
}

fn write_status(v: serde_json::Value) {
    let p = status_file();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

fn locked() -> bool {
    // the service has no session of its own: the person's graphical one (logind's Display session)
    let uid = unsafe { libc::getuid() }.to_string();
    let id = std::env::var("XDG_SESSION_ID").ok().filter(|s| !s.is_empty()).or_else(|| hearth_g15::run_out(&["loginctl", "show-user", &uid, "-p", "Display", "--value"], 2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
    let Some(id) = id else { return false };
    hearth_g15::run_out(&["loginctl", "show-session", &id, "-p", "LockedHint", "--value"], 2).map(|s| s.trim() == "yes").unwrap_or(false)
}

/// The programs running (their names), from /proc.
fn running(names: &[&str]) -> bool {
    let Ok(rd) = std::fs::read_dir("/proc") else { return false };
    rd.filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| std::fs::read_to_string(e.path().join("comm")).map(|c| names.contains(&c.trim())).unwrap_or(false))
}

/// Is Steam's Game Mode on (gamescope running as the session, no desktop compositor)? Then the cooler's screen can
/// only be reached through Hearth's gamescope. Looked at every 5 seconds at most.
pub fn game_mode() -> bool {
    use std::sync::Mutex;
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    if let Ok(v) = std::env::var("HEARTH_COOLER_GAME_MODE") {
        return v == "1";
    }
    let mut l = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, v)) = *l {
        if at.elapsed() < Duration::from_secs(5) {
            return v;
        }
    }
    let v = running(&["gamescope", "gamescope-wl"]) && !running(&["firebox", "labwc", "kwin_wayland"]);
    *l = Some((Instant::now(), v));
    v
}

/// A service started by systemd may not be told which Wayland desktop to use: the person's own socket then.
/// (Looked for again when that desktop has ended: the next one's can have another name.) False: no desktop is running.
fn find_wayland() -> bool {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    // (a socket left behind by a desktop that's gone doesn't answer)
    let answers = |n: &str| std::os::unix::net::UnixStream::connect(run.join(n)).is_ok();
    if std::env::var("WAYLAND_DISPLAY").map(|d| answers(&d)).unwrap_or(false) {
        return true;
    }
    let mut socks: Vec<String> = std::fs::read_dir(&run).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("wayland-") && !n.ends_with(".lock")).collect()).unwrap_or_default();
    socks.sort();
    match socks.iter().find(|s| answers(s)) {
        Some(s) => {
            std::env::set_var("WAYLAND_DISPLAY", s);
            true
        }
        None => false,
    }
}

/// Everything one picture needs, kept between pictures.
pub struct Painter {
    pub reader: Reader,
    pub watch: Watch,
    pub conf: Conf,
    conf_at: Option<std::time::SystemTime>,
    pub accent: [u8; 3],
    pic_path: String,
    pic: Vec<(Vec<u8>, u32)>,
    pic_err: String,
    pic_i: usize,
    started: Instant,
    face_since: Instant,
    last_face: String,
}

impl Default for Painter {
    fn default() -> Self {
        Painter::new()
    }
}

impl Painter {
    pub fn new() -> Painter {
        Painter {
            reader: Reader::new(),
            watch: Watch::default(),
            conf: Conf::load(),
            conf_at: None,
            accent: face::accent_of(&hearth_ui::theme::load()),
            pic_path: String::new(),
            pic: Vec::new(),
            pic_err: String::new(),
            pic_i: 0,
            started: Instant::now(),
            face_since: Instant::now(),
            last_face: String::new(),
        }
    }

    /// The person's choices again when the file changed (a change in the app shows at once).
    fn reload(&mut self) {
        let at = std::fs::metadata(hearth_oss_kit_a::settings_path(crate::APP)).and_then(|m| m.modified()).ok();
        if at != self.conf_at {
            self.conf_at = at;
            self.conf = Conf::load();
            self.accent = face::accent_of(&hearth_ui::theme::load());
        }
        if self.conf.picture != self.pic_path {
            self.pic_path = self.conf.picture.clone();
            self.pic_i = 0;
            (self.pic, self.pic_err) = if self.pic_path.is_empty() { (Vec::new(), String::new()) } else { match face::load_picture(&self.pic_path) { Ok(p) => (p, String::new()), Err(e) => (Vec::new(), e) } };
        }
    }

    /// One picture: (the picture, how long until the next one, what shows).
    pub fn paint(&mut self) -> (tiny_skia::Pixmap, Duration, serde_json::Value) {
        self.reload();
        let c = self.conf.clone();
        let mut faces: Vec<&str> = c.order.iter().map(|s| s.as_str()).filter(|f| c.face_on(f)).collect();
        if c.game {
            faces.push("game");
        }
        let d = self.reader.read(&faces);
        let (hot, tell) = self.watch.check(&c, &d);
        for h in &tell {
            crate::warn::tell(h, c.unit_f);
        }
        let secs = self.started.elapsed().as_secs();
        let (f, next) = pick(&c, &d, hot.is_some(), secs);
        if f != self.last_face {
            self.last_face = f.clone();
            self.face_since = Instant::now();
            self.pic_i = 0;
        }
        let (h, _) = d.local();
        let gif = f == "picture" && self.pic.len() > 1;
        let wait = if gif {
            let ms = self.pic[self.pic_i % self.pic.len()].1;
            Duration::from_millis(ms as u64)
        } else {
            Duration::from_secs(1)
        };
        let pic = self.pic.get(self.pic_i % self.pic.len().max(1)).map(|p| p.0.as_slice());
        if gif {
            self.pic_i += 1;
        }
        let name = std::path::Path::new(&c.picture).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let ctx = Ctx { conf: &c, data: &d, accent: self.accent, hot: hot.as_ref(), picture: pic, picture_name: &name, picture_moves: self.pic.len() > 1 };
        let pm = face::draw(&f, &ctx, c.brightness_at(h), c.rotate == "upside-down");
        let st = json!({
            "face": f,
            "next": next.as_ref().map(|n| n.0.clone()),
            "nextIn": next.as_ref().map(|n| n.1),
            "hot": hot.as_ref().map(|h: &Hot| h.words(c.unit_f)),
            "pictureError": self.pic_err,
            "at": crate::data::now_secs() * 1000,
        });
        (pm, wait, st)
    }
}

/// Premultiplied RGBA (tiny-skia) → the screen's BGRA (wl_shm ARGB8888 little-endian, DRM XRGB8888), scaled to w x h.
pub fn to_bgra(src: &[u8], w: u32, h: u32, out: &mut [u8]) {
    let (sw, sh) = (crate::W, crate::H);
    for y in 0..h {
        let sy = (y * sh / h.max(1)).min(sh - 1);
        for x in 0..w {
            let sx = (x * sw / w.max(1)).min(sw - 1);
            let s = ((sy * sw + sx) * 4) as usize;
            let o = ((y * w + x) * 4) as usize;
            if o + 3 < out.len() && s + 3 < src.len() {
                out[o] = src[s + 2];
                out[o + 1] = src[s + 1];
                out[o + 2] = src[s];
                out[o + 3] = 255;
            }
        }
    }
}

// ------------------------------------------------------------------ Wayland (Desktop Mode)

mod wl {
    use smithay_client_toolkit::{
        compositor::{CompositorHandler, CompositorState},
        delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
        registry_handlers,
        shell::{
            wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
            WaylandSurface,
        },
        shm::{slot::{Buffer, SlotPool}, Shm, ShmHandler},
    };
    use wayland_client::{
        globals::registry_queue_init,
        protocol::{wl_output, wl_shm, wl_surface},
        Connection, QueueHandle,
    };

    pub struct St {
        registry: RegistryState,
        outputs: OutputState,
        shm: Shm,
        pub layer: Option<LayerSurface>,
        pub size: (u32, u32),
        pub configured: bool,
        pub closed: bool,
        /// the cooler's output went away (unplugged, turned off)
        pub gone: bool,
        pool: Option<SlotPool>,
        buffer: Option<Buffer>,
        want: String,
    }

    impl CompositorHandler for St {
        fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
        fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
        fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
        fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
        fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    }
    impl OutputHandler for St {
        fn output_state(&mut self) -> &mut OutputState {
            &mut self.outputs
        }
        fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
        fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
        fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, o: wl_output::WlOutput) {
            if self.outputs.info(&o).and_then(|i| i.name).as_deref() == Some(self.want.as_str()) {
                self.gone = true;
            }
        }
    }
    impl LayerShellHandler for St {
        fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
            self.closed = true;
        }
        fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
            if c.new_size.0 > 0 && c.new_size.1 > 0 {
                self.size = c.new_size;
            }
            self.configured = true;
        }
    }
    impl ShmHandler for St {
        fn shm_state(&mut self) -> &mut Shm {
            &mut self.shm
        }
    }
    impl ProvidesRegistryState for St {
        fn registry(&mut self) -> &mut RegistryState {
            &mut self.registry
        }
        registry_handlers![OutputState];
    }
    delegate_compositor!(St);
    delegate_output!(St);
    delegate_shm!(St);
    delegate_layer!(St);
    delegate_registry!(St);

    pub struct Wl {
        pub conn: Connection,
        pub queue: wayland_client::EventQueue<St>,
        pub st: St,
    }

    /// The cooler's screen as a layer-shell surface (none: no Wayland, no layer-shell, or that screen isn't there).
    pub fn open(output_name: &str) -> Result<Wl, String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland desktop ({e})"))?;
        let (globals, mut queue) = registry_queue_init::<St>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh).map_err(|_| "the desktop has no wl_compositor".to_string())?;
        let shell = LayerShell::bind(&globals, &qh).map_err(|_| "the desktop can't show layer-shell surfaces".to_string())?;
        let shm = Shm::bind(&globals, &qh).map_err(|_| "the desktop has no shared memory (wl_shm)".to_string())?;
        let mut st = St { registry: RegistryState::new(&globals), outputs: OutputState::new(&globals, &qh), shm, layer: None, size: (crate::W, crate::H), configured: false, closed: false, gone: false, pool: None, buffer: None, want: output_name.to_string() };
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
        let out = st.outputs.outputs().find(|o| st.outputs.info(o).and_then(|i| i.name).as_deref() == Some(output_name)).ok_or_else(|| format!("the desktop doesn't have {output_name} on"))?;
        let surface = compositor.create_surface(&qh);
        let layer = shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("hearth-cooler-screen"), Some(&out));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, 0);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        st.layer = Some(layer);
        st.pool = Some(SlotPool::new((crate::W * crate::H * 4) as usize, &st.shm).map_err(|e| e.to_string())?);
        let mut w = Wl { conn, queue, st };
        for _ in 0..20 {
            if w.st.configured {
                break;
            }
            w.queue.blocking_dispatch(&mut w.st).map_err(|e| e.to_string())?;
        }
        if !w.st.configured {
            return Err("the desktop didn't place the cooler's picture".into());
        }
        Ok(w)
    }

    impl Wl {
        /// Puts this picture (premultiplied RGBA, 640 x 480) on the screen.
        pub fn show(&mut self, rgba: &[u8]) -> Result<(), String> {
            let (w, h) = self.st.size;
            let Some(pool) = self.st.pool.as_mut() else { return Err("no memory for the picture".into()) };
            let (buffer, canvas) = pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888).map_err(|e| e.to_string())?;
            super::to_bgra(rgba, w, h, canvas);
            let Some(layer) = self.st.layer.as_ref() else { return Err("no surface".into()) };
            layer.wl_surface().damage_buffer(0, 0, w as i32, h as i32);
            buffer.attach_to(layer.wl_surface()).map_err(|e| format!("{e:?}"))?;
            layer.commit();
            self.st.buffer = Some(buffer);
            self.conn.flush().map_err(|e| e.to_string())
        }

        /// Waits up to `ms` for the desktop's events, then handles them.
        pub fn wait(&mut self, ms: i32) -> Result<(), String> {
            use std::os::fd::AsRawFd;
            self.conn.flush().map_err(|e| e.to_string())?;
            if let Some(guard) = self.queue.prepare_read() {
                let fd = guard.connection_fd().as_raw_fd();
                let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                let r = unsafe { libc::poll(&mut pfd, 1, ms.max(0)) };
                if r > 0 {
                    guard.read().map_err(|e| e.to_string())?;
                }
            }
            self.queue.dispatch_pending(&mut self.st).map_err(|e| e.to_string())?;
            Ok(())
        }
    }
}

// ------------------------------------------------------------------ the screen borrowed from the desktop

/// The helper's own unit, apart from the faces' service: the app starting again never gives the screen back.
pub const LENT_UNIT: &str = "hearth-cooler-lent.service";

/// "DP-3" and the process that holds it, from cooler-frame.leased.
fn parse_leased(t: &str) -> Option<(String, u32)> {
    let mut l = t.lines();
    let name = l.next()?.trim().to_string();
    let pid = l.next()?.trim().parse().ok()?;
    (!name.is_empty()).then_some((name, pid))
}

/// The screen that's borrowed right now (its helper is really running, not only its mark left behind).
pub fn lent_now() -> Option<String> {
    let (name, pid) = parse_leased(&std::fs::read_to_string(frame_file().with_extension("leased")).ok()?)?;
    // (the kernel keeps a program's first 15 letters)
    std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().filter(|c| c.trim() == "hearth-cooler-k").map(|_| name)
}

/// hearth-cooler-kms of the session in use: the Hearth Store's copy, next to its nimbus-session.
fn kms_program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HEARTH_COOLER_KMS") {
        return Some(PathBuf::from(p));
    }
    let s = hearth_g15::run_out(&["/usr/libexec/hearth/hearth-part", "path", "hearth-session", "/usr/bin/nimbus-session"], 5)?;
    let p = PathBuf::from(s.trim()).parent()?.join("gamescope/hearth-cooler-kms");
    p.exists().then_some(p)
}

/// Where a helper that borrowed the screen but couldn't draw on it is remembered (its path, then why), so the next
/// sign-in shows the faces the old way. Look again, and turning it on, forget it; a newer Session part is tried by itself.
fn lent_failed_file() -> PathBuf {
    gamescope_failed_file().with_file_name("cooler-lent-failed")
}
fn lent_try_again() {
    let _ = std::fs::remove_file(lent_failed_file());
}

fn user_systemd(args: &[&str]) -> bool {
    let mut v = vec!["systemctl".to_string(), "--user".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    hearth_ui::run::blocking(&v).ok
}

/// Borrows the cooler's screen (or finds it borrowed already). Err: why not, in plain words.
pub fn borrow(name: &str) -> Result<(), String> {
    if lent_now().as_deref() == Some(name) {
        return Ok(());
    }
    let old = "it needs the Session update from the Hearth Store";
    let kms = kms_program().ok_or(old)?;
    let k = kms.to_string_lossy().to_string();
    if hearth_g15::run_out(&[&k, "--version"], 5).map(|v| v.trim() == "hearth-cooler-kms 1").unwrap_or(true) {
        return Err(old.into());
    }
    if std::fs::read_to_string(lent_failed_file()).map(|t| t.lines().next() == Some(&k)).unwrap_or(false) {
        return Err("the graphics card couldn't draw on it when it was borrowed. Look again tries once more".into());
    }
    let leased = frame_file().with_extension("leased");
    if let Some(d) = leased.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    user_systemd(&["stop", LENT_UNIT]);
    user_systemd(&["reset-failed", LENT_UNIT]);
    let _ = std::fs::remove_file(&leased);
    let mut cmd = vec!["systemd-run".to_string(), "--user".into(), "--quiet".into(), format!("--unit={LENT_UNIT}"), "--property=Nice=10".into(), "--property=RemainAfterExit=no".into()];
    for v in ["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"] {
        if let Ok(x) = std::env::var(v) {
            cmd.push(format!("--setenv={v}={x}"));
        }
    }
    cmd.extend([k.clone(), "--wayland".into(), "--connector".into(), name.to_string()]);
    let o = hearth_ui::run::blocking(&cmd);
    if !o.ok {
        return Err(format!("its helper didn't start ({})", o.why()));
    }
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(200));
        if lent_now().as_deref() == Some(name) {
            return Ok(());
        }
        let code = hearth_g15::run_out(&["systemctl", "--user", "show", "-p", "ActiveState", "-p", "ExecMainStatus", LENT_UNIT], 3).unwrap_or_default();
        if code.contains("ActiveState=failed") {
            return Err(if code.lines().any(|l| l == "ExecMainStatus=1") {
                let f = lent_failed_file();
                if let Some(d) = f.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(&f, format!("{k}\nborrowed, but nothing could be drawn on it\n"));
                "the graphics card couldn't draw on it when it was borrowed".into()
            } else {
                "the desktop or the graphics driver doesn't lend it".into()
            });
        }
    }
    give_back();
    Err("its helper didn't answer".into())
}

/// The screen given back to the desktop.
pub fn give_back() {
    user_systemd(&["stop", LENT_UNIT]);
    user_systemd(&["reset-failed", LENT_UNIT]);
    let _ = std::fs::remove_file(frame_file().with_extension("leased"));
}

/// One picture for hearth-cooler-kms, replaced whole.
fn put_frame(buf: &[u8]) {
    let f = frame_file();
    let tmp = f.with_extension("tmp");
    if std::fs::write(&tmp, buf).is_ok() {
        let _ = std::fs::rename(&tmp, &f);
    }
}

/// Desktop Mode with the screen borrowed: a picture a second until it's taken back or the app is turned off.
fn lent_frames(p: &mut Painter, name: &str) {
    let mut lock_at = Instant::now() - Duration::from_secs(60);
    let mut is_locked = false;
    let mut buf = vec![0u8; (crate::W * crate::H * 4) as usize];
    while lent_now().as_deref() == Some(name) {
        if lock_at.elapsed() >= Duration::from_secs(5) {
            lock_at = Instant::now();
            is_locked = p.conf.off_locked && locked();
        }
        let (pm, wait, mut st) = p.paint();
        if !p.conf.on {
            return;
        }
        if is_locked {
            st["locked"] = json!(true);
            buf.iter_mut().for_each(|b| *b = 0);
        } else {
            to_bgra(pm.data(), crate::W, crate::H, &mut buf);
        }
        put_frame(&buf);
        st["lent"] = json!(true);
        write_status(st);
        std::thread::sleep(if is_locked { Duration::from_secs(5) } else { wait });
    }
}

/// What the Screen page says under "Never use it as a desktop screen": how it's kept off right now (red flag 18).
pub fn kept_off_words(status: &serde_json::Value) -> String {
    if status.get("lent").and_then(|l| l.as_bool()).unwrap_or(false) {
        return "Not part of the desktop now: no pointer, window, game or screenshot can reach it".into();
    }
    match status.get("apart").and_then(|a| a.as_str()) {
        Some(why) => format!("Kept far from the others, but a quick move of the pointer can still reach it: {why}"),
        None => "Hearth keeps windows, Game Mode and the main screen off it".into(),
    }
}

/// The service: runs until Hearth Cooler Screen is turned off (then exits, and the unit is gone).
pub fn run() -> i32 {
    let mut painter = Painter::new();
    let mut said = String::new();
    loop {
        let desktop = find_wayland();
        painter.conf = Conf::load();
        if !painter.conf.on {
            if lent_now().is_some() {
                give_back();
            }
            write_status(json!({"off": true, "at": crate::data::now_secs() * 1000}));
            return 0;
        }
        let problem = if game_mode() {
            // Game Mode: the picture goes to Hearth's gamescope (it shows it when it can)
            game_mode_frames(&mut painter);
            continue;
        } else {
            let why = match desktop.then(crate::screen::connector).flatten() {
                None => String::new(),
                Some(n) => match borrow(&n) {
                    Ok(()) => {
                        said.clear();
                        lent_frames(&mut painter, &n);
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                    Err(why) => why,
                },
            };
            match crate::screen::set_on(true).and_then(|_| crate::screen::cooler(&crate::screen::outputs()).ok_or_else(|| "The cooler's screen isn't connected".to_string())) {
                Err(e) => e,
                Ok(c) => match wl::open(&c.name) {
                    Err(e) => format!("Couldn't show on the cooler's screen: {e}"),
                    Ok(mut w) => {
                        said.clear();
                        desktop_frames(&mut painter, &mut w, &why);
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                },
            }
        };
        if problem != said {
            eprintln!("hearth-cooler-screen: {problem}");
            said = problem.clone();
        }
        write_status(json!({"error": problem, "at": crate::data::now_secs() * 1000}));
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// Desktop Mode: a picture a second until the screen goes away or the app is turned off.
fn desktop_frames(p: &mut Painter, w: &mut wl::Wl, why: &str) {
    let mut lock_at = Instant::now() - Duration::from_secs(60);
    let mut is_locked = false;
    loop {
        if lock_at.elapsed() >= Duration::from_secs(5) {
            lock_at = Instant::now();
            is_locked = p.conf.off_locked && locked();
        }
        let (pm, wait, mut st) = p.paint();
        if !p.conf.on {
            return;
        }
        let shown = if is_locked { vec![0u8; pm.data().len()] } else { pm.data().to_vec() };
        if is_locked {
            st["locked"] = json!(true);
        }
        st["apart"] = json!(why);
        if let Err(e) = w.show(&shown) {
            write_status(json!({"error": format!("Couldn't show on the cooler's screen: {e}"), "at": crate::data::now_secs() * 1000}));
            return;
        }
        write_status(st);
        let until = Instant::now() + if is_locked { Duration::from_secs(5) } else { wait };
        while Instant::now() < until {
            let left = until.saturating_duration_since(Instant::now()).as_millis() as i32;
            if w.wait(left.max(1)).is_err() || w.st.closed || w.st.gone {
                return;
            }
        }
    }
}

/// Where the session marks Hearth's gamescope as failed (nimbus-session's cooler block): its path, then when and why.
pub fn gamescope_failed_file() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".local/state")).join("hearth/cooler-gamescope-failed")
}
/// "Dec 18, 3:12 AM: ended right after starting (code 1)", when Hearth's gamescope stopped Game Mode before.
pub fn gamescope_failed() -> Option<String> {
    let t = std::fs::read_to_string(gamescope_failed_file()).ok()?;
    let mut l = t.lines();
    l.next()?;
    Some(l.next().unwrap_or("it stopped Game Mode").trim().to_string())
}
/// Try again: the mark goes, so the next time Game Mode starts it uses Hearth's gamescope again (with the same guard).
pub fn gamescope_try_again() -> Result<(), String> {
    match std::fs::remove_file(gamescope_failed_file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Couldn't clear it: {e}")),
    }
}

/// Why the cooler's screen isn't showing in Game Mode, in plain words (the app's Screen page shows it, with Try again
/// when Hearth's gamescope was stopped). `taken`: hearth-cooler-kms showed a picture in the last 10 seconds.
pub fn game_mode_words(c: &Conf, taken: bool, failed: Option<&str>) -> Option<String> {
    if !c.game_mode {
        return Some("Off in Game Mode: you turned off Show the cooler screen in Game Mode".into());
    }
    if taken {
        return None;
    }
    Some(match failed {
        Some(w) => format!("Dark in Game Mode: Hearth's gamescope stopped Game Mode ({w}), so Game Mode uses the regular one"),
        None => "Dark in Game Mode: Hearth's gamescope comes with the Session update from the Hearth Store, and shows it from the next time Game Mode starts".into(),
    })
}

/// Game Mode: the picture written for Hearth's gamescope (its helper, hearth-cooler-kms, shows it), a picture a second,
/// until Game Mode ends. With Show the cooler screen in Game Mode off, one black picture (so a helper already showing
/// goes dark) and nothing more.
fn game_mode_frames(p: &mut Painter) {
    let f = frame_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut buf = vec![0u8; (crate::W * crate::H * 4) as usize];
    let mut dark = false;
    while game_mode() {
        let (pm, wait, mut st) = p.paint();
        if !p.conf.on {
            let _ = std::fs::remove_file(&f);
            return;
        }
        let tmp = f.with_extension("tmp");
        if p.conf.game_mode {
            dark = false;
            to_bgra(pm.data(), crate::W, crate::H, &mut buf);
            if std::fs::write(&tmp, &buf).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        } else if !dark {
            dark = true;
            buf.iter_mut().for_each(|b| *b = 0);
            if std::fs::write(&tmp, &buf).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
        let taken = std::fs::read_to_string(f.with_extension("taken")).ok().and_then(|t| t.trim().parse::<i64>().ok()).map(|t| crate::data::now_secs() - t < 10).unwrap_or(false);
        st["gameMode"] = json!(true);
        let failed = gamescope_failed();
        if failed.is_some() {
            st["gamescopeFailed"] = json!(true);
        }
        if let Some(w) = game_mode_words(&p.conf, taken, failed.as_deref()) {
            st["error"] = json!(w);
        }
        write_status(st);
        std::thread::sleep(if p.conf.game_mode { wait } else { Duration::from_secs(2) });
    }
    let _ = std::fs::remove_file(&f);
}

// ------------------------------------------------------------------ the service's file

pub const UNIT: &str = "hearth-cooler-screen.service";

/// The service's file (in your own systemd folder): it starts the Store's command, so the newest copy runs.
pub fn unit_text(me: &str) -> String {
    let start = format!("{me} --show");
    format!(
        "# Hearth Cooler Screen: the faces on your cooler's screen (made by Hearth Cooler Screen when you turned it on; Off removes it)\n[Unit]\nDescription=Hearth Cooler Screen: the faces on your cooler's screen\nStartLimitIntervalSec=300\nStartLimitBurst=5\n\n[Service]\nExecStart={start}\nRestart=on-failure\nRestartSec=10\nNice=10\n\n[Install]\nWantedBy=default.target\n"
    )
}

/// On: the service made and started (from your next sign-in too). Off: stopped, its file removed, the screen off.
pub fn set_service(on: bool) -> Result<(), String> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    let unit = base.join("systemd/user").join(UNIT);
    let sc = |args: &[&str]| {
        let mut v = vec!["systemctl".to_string(), "--user".into()];
        v.extend(args.iter().map(|s| s.to_string()));
        hearth_ui::run::blocking(&v)
    };
    if on {
        lent_try_again();
        // the Store's command for it (~/.local/bin, which always starts its newest copy), else this program
        let store_bin = hearth_ui::paths::home().join(".local/bin/hearth-cooler-screen-app");
        let me = if store_bin.exists() { store_bin.to_string_lossy().to_string() } else { std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| "hearth-cooler-screen-app".into()) };
        std::fs::create_dir_all(unit.parent().unwrap_or(&base)).map_err(|e| e.to_string())?;
        hearth_ui::settings_file::write_text(&unit, &unit_text(&me)).map_err(|e| e.to_string())?;
        let _ = sc(&["daemon-reload"]);
        let o = sc(&["enable", "--now", UNIT]);
        if !o.ok {
            return Err(format!("Couldn't start it: {}", o.why()));
        }
        let _ = sc(&["restart", UNIT]);
    } else {
        let _ = sc(&["disable", "--now", UNIT]);
        let _ = std::fs::remove_file(&unit);
        let _ = sc(&["daemon-reload"]);
        if lent_now().is_some() {
            give_back();
            let _ = std::fs::remove_file(frame_file());
            crate::screen::off_after_lent()?;
        } else {
            crate::screen::set_on(false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Game, Song};

    #[test]
    fn the_borrowed_screen_and_its_words() {
        assert_eq!(parse_leased("DP-3\n812\n"), Some(("DP-3".into(), 812)));
        assert_eq!(parse_leased("DP-3\n"), None, "no process: a mark nobody stands behind");
        assert_eq!(parse_leased(""), None);
        assert!(kept_off_words(&json!({"lent": true})).starts_with("Not part of the desktop now"));
        assert!(kept_off_words(&json!({"apart": "its helper didn't start"})).ends_with("can still reach it: its helper didn't start"));
        assert_eq!(kept_off_words(&serde_json::Value::Null), "Hearth keeps windows, Game Mode and the main screen off it", "no word from the service: nothing claimed");
    }

    #[test]
    fn which_face_shows() {
        let c = Conf::default();
        let mut d = Data::default();
        assert_eq!(pick(&c, &d, false, 0).0, "temps");
        assert_eq!(pick(&c, &d, false, 10).0, "clock");
        assert_eq!(pick(&c, &d, false, 12), ("clock".to_string(), Some(("picture".to_string(), 8))), "board 2: next: Clock in 8 s");
        assert_eq!(pick(&c, &d, false, 20).0, "picture");
        assert_eq!(pick(&c, &d, false, 30).0, "ithil", "her room is always there (Show her room)");
        let mut quiet = c.clone();
        quiet.ithil_room = false;
        assert_eq!(pick(&quiet, &d, false, 30).0, "temps", "Now playing and Ithil wait for music and words");
        d.now = 1000;
        d.ithil = Some("Tea's on.".into());
        d.ithil_at = 995_000;
        assert_eq!(pick(&quiet, &d, false, 0).0, "ithil", "her news takes over while the bubble shows");
        d.ithil = None;
        d.song = Some(Song { title: "Embers".into(), playing: true, ..Song::default() });
        assert_eq!(pick(&c, &d, false, 30).0, "music");
        d.game = Some(Game { name: "Iron Horizon".into(), since: 0 });
        assert_eq!(pick(&c, &d, false, 30).0, "game", "a game takes over");
        assert_eq!(pick(&c, &d, true, 30).0, "temps", "a warning comes first");
        let mut off = c.clone();
        off.game = false;
        assert_eq!(pick(&off, &d, false, 30).0, "music");
    }

    #[test]
    fn game_mode_says_why_its_dark() {
        let mut c = Conf::default();
        assert_eq!(game_mode_words(&c, true, None), None, "showing: nothing to say");
        assert!(game_mode_words(&c, false, None).unwrap().contains("Session update"));
        let w = game_mode_words(&c, false, Some("Dec 18, 3:12 AM: ended right after starting (code 1)")).unwrap();
        assert!(w.contains("stopped Game Mode (Dec 18") && w.contains("regular one"), "{w}");
        c.game_mode = false;
        assert!(game_mode_words(&c, true, None).unwrap().contains("you turned off"));
    }

    #[test]
    fn the_sessions_failure_mark_reads_and_try_again_clears_it() {
        let d = std::env::temp_dir().join(format!("cooler-gs-{}", std::process::id()));
        std::fs::create_dir_all(d.join("hearth")).unwrap();
        std::env::set_var("XDG_STATE_HOME", &d);
        assert_eq!(gamescope_failed(), None);
        std::fs::write(d.join("hearth/cooler-gamescope-failed"), "/home/c/.local/share/hearth/parts/hearth-session/1.18.7/gamescope/gamescope\nDec 18, 3:12 AM: crashed (code 139)\n").unwrap();
        assert_eq!(gamescope_failed().as_deref(), Some("Dec 18, 3:12 AM: crashed (code 139)"));
        gamescope_try_again().unwrap();
        assert_eq!(gamescope_failed(), None);
        gamescope_try_again().unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_screens_bgra() {
        let mut src = vec![0u8; (crate::W * crate::H * 4) as usize];
        src[0..4].copy_from_slice(&[10, 20, 30, 255]);
        let mut out = vec![0u8; (crate::W * crate::H * 4) as usize];
        to_bgra(&src, crate::W, crate::H, &mut out);
        assert_eq!(&out[0..4], &[30, 20, 10, 255]);
    }

    #[test]
    fn the_service_runs_the_stores_copy() {
        let t = unit_text("/home/c/.local/share/hearth/parts/hearth-cooler-screen-app/x");
        assert!(t.contains("--show") && t.contains("WantedBy=default.target"));
        assert!(t.contains("Restart=on-failure") && t.contains("StartLimitBurst"));
    }
}
