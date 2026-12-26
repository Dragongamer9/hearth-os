//! A screen nobody sees, for trying an app: a compositor without a monitor, and a look at which windows came up on it.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wayland_client::{
    event_created_child,
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{zwlr_foreign_toplevel_handle_v1 as handle, zwlr_foreign_toplevel_manager_v1 as manager};

pub struct Screen {
    comp: Child,
    bus: Option<Child>,
    pub dir: PathBuf,
    pub wayland: String,
    pub x11: String,
    pub who: u32,
}

/// A command as that person, in a group of its own.
pub fn as_who(c: &mut Command, who: u32) -> &mut Command {
    // The screen's and the sound's devices, as who's signed in at the PC has them.
    use std::os::unix::fs::MetadataExt;
    let mut groups: Vec<libc::gid_t> =
        ["/dev/dri", "/dev/snd", "/dev/input"].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.gid()).filter(|g| *g != 0).collect();
    groups.sort();
    groups.dedup();
    unsafe {
        c.pre_exec(move || {
            libc::setsid();
            if libc::getuid() == 0 {
                libc::setgroups(groups.len(), groups.as_ptr());
                if libc::setresgid(who, who, who) != 0 || libc::setresuid(who, who, who) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        })
    }
}

pub fn end(c: &mut Child) {
    unsafe { libc::kill(-(c.id() as i32), libc::SIGTERM) };
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(3) {
        if matches!(c.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    unsafe { libc::kill(-(c.id() as i32), libc::SIGKILL) };
    let _ = c.wait();
}

impl Screen {
    pub fn open(dir: &Path, who: u32) -> Result<Screen, String> {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("home")).map_err(|e| e.to_string())?;
        for d in [dir.to_path_buf(), dir.join("home")] {
            let _ = std::os::unix::fs::chown(&d, Some(who), Some(who));
            let _ = std::fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        }
        let comp = ["labwc", "firebox", "cage"].iter().find_map(|n| ["/bin", "/usr/bin"].iter().map(|d| format!("{d}/{n}")).find(|p| Path::new(p).exists())).ok_or("there's no compositor to try it on")?;
        let log = std::fs::File::create(dir.join("compositor.log")).map_err(|e| e.to_string())?;
        let says = "sh -c 'echo \"$WAYLAND_DISPLAY|$DISPLAY\" > $XDG_RUNTIME_DIR/ready.new; mv $XDG_RUNTIME_DIR/ready.new $XDG_RUNTIME_DIR/ready'";
        let mut c = Command::new(&comp);
        c.args(["-s", says])
            .env_clear()
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .env("HOME", dir.join("home"))
            .env("XDG_RUNTIME_DIR", dir)
            .env("WLR_BACKENDS", "headless")
            .env("WLR_LIBINPUT_NO_DEVICES", "1")
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
        let comp = as_who(&mut c, who).spawn().map_err(|e| e.to_string())?;
        let mut s = Screen { comp, bus: None, dir: dir.into(), wayland: String::new(), x11: String::new(), who };
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(20) {
            if let Ok(r) = std::fs::read_to_string(dir.join("ready")) {
                let (w, x) = r.trim().split_once('|').unwrap_or_default();
                (s.wayland, s.x11) = (w.into(), x.into());
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if s.wayland.is_empty() {
            return Err(format!("the screen to try it on didn't come up: {}", std::fs::read_to_string(dir.join("compositor.log")).unwrap_or_default().lines().rev().take(3).collect::<Vec<_>>().join(" / ")));
        }
        // (a message bus with nobody on it: starting the PC's own services for it would be another desktop)
        let conf = dir.join("bus.conf");
        std::fs::write(&conf, format!("<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\"><busconfig><type>session</type><listen>unix:path={}/bus</listen><auth>EXTERNAL</auth><policy context=\"default\"><allow send_destination=\"*\" eavesdrop=\"true\"/><allow eavesdrop=\"true\"/><allow own=\"*\"/></policy></busconfig>", dir.display())).map_err(|e| e.to_string())?;
        let mut b = Command::new("dbus-daemon");
        b.args([&format!("--config-file={}", conf.display()), "--nofork", "--nopidfile"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", dir.join("home"))
            .env("XDG_RUNTIME_DIR", dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        s.bus = as_who(&mut b, who).spawn().ok();
        Ok(s)
    }

    /// The windows on it: (the app's name for itself, the title).
    pub fn windows(&self) -> Vec<(String, String)> {
        let Ok(s) = std::os::unix::net::UnixStream::connect(self.dir.join(&self.wayland)) else { return vec![] };
        let Ok(c) = Connection::from_socket(s) else { return vec![] };
        let mut q = c.new_event_queue();
        c.display().get_registry(&q.handle(), ());
        let mut l = List::default();
        for _ in 0..3 {
            if q.roundtrip(&mut l).is_err() {
                break;
            }
        }
        l.0.into_iter().map(|(_, a, t)| (a, t)).collect()
    }

    pub fn picture(&self, to: &Path) -> bool {
        let there = self.dir.join("shot.png");
        let mut c = Command::new("grim");
        c.arg(&there).env_clear().env("PATH", "/usr/bin:/bin").env("XDG_RUNTIME_DIR", &self.dir).env("WAYLAND_DISPLAY", &self.wayland).stdout(Stdio::null()).stderr(Stdio::null());
        as_who(&mut c, self.who).status().is_ok_and(|s| s.success()) && std::fs::copy(&there, to).is_ok()
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        end(&mut self.comp);
        if let Some(b) = &mut self.bus {
            end(b);
        }
    }
}

#[derive(Default)]
struct List(Vec<(wayland_client::backend::ObjectId, String, String)>);

impl Dispatch<wl_registry::WlRegistry, ()> for List {
    fn event(_: &mut Self, r: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, q: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            if interface == manager::ZwlrForeignToplevelManagerV1::interface().name {
                r.bind::<manager::ZwlrForeignToplevelManagerV1, _, _>(name, version.min(3), q, ());
            }
        }
    }
}
impl Dispatch<wl_seat::WlSeat, ()> for List {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<manager::ZwlrForeignToplevelManagerV1, ()> for List {
    fn event(l: &mut Self, _: &manager::ZwlrForeignToplevelManagerV1, e: manager::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let manager::Event::Toplevel { toplevel } = e {
            l.0.push((toplevel.id(), String::new(), String::new()));
        }
    }
    event_created_child!(List, manager::ZwlrForeignToplevelManagerV1, [manager::EVT_TOPLEVEL_OPCODE => (handle::ZwlrForeignToplevelHandleV1, ())]);
}
impl Dispatch<handle::ZwlrForeignToplevelHandleV1, ()> for List {
    fn event(l: &mut Self, h: &handle::ZwlrForeignToplevelHandleV1, e: handle::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(w) = l.0.iter_mut().find(|w| w.0 == h.id()) else { return };
        match e {
            handle::Event::AppId { app_id } => w.1 = app_id,
            handle::Event::Title { title } => w.2 = title,
            _ => {}
        }
    }
}
