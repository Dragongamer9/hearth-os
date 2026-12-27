//! A screen nobody sees, for trying an app: a compositor without a monitor, and a look at which windows came up on it.

use std::collections::BTreeSet;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use wayland_client::{event_created_child, protocol::wl_registry, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{zwlr_foreign_toplevel_handle_v1 as handle, zwlr_foreign_toplevel_manager_v1 as manager};
use wayland_protocols_wlr::virtual_pointer::v1::client::{zwlr_virtual_pointer_manager_v1 as pointers, zwlr_virtual_pointer_v1 as pointer};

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
        // (an empty screen answers nothing: its own menu, with a click beside the window, looked like the app's answer)
        let conf = dir.join("compositor");
        std::fs::create_dir_all(&conf).map_err(|e| e.to_string())?;
        let none: String = ["Left", "Middle", "Right"].iter().map(|b| format!("<mousebind button=\"{b}\" action=\"Press\"><action name=\"None\"/></mousebind>")).collect();
        std::fs::write(conf.join("rc.xml"), format!("<?xml version=\"1.0\"?><labwc_config><mouse><default/><context name=\"Root\">{none}</context></mouse></labwc_config>")).map_err(|e| e.to_string())?;
        let says = "sh -c 'echo \"$WAYLAND_DISPLAY|$DISPLAY\" > $XDG_RUNTIME_DIR/ready.new; mv $XDG_RUNTIME_DIR/ready.new $XDG_RUNTIME_DIR/ready'";
        let mut c = Command::new(&comp);
        if !comp.ends_with("cage") {
            c.arg("-C").arg(&conf);
        }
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

const TILE: usize = 20;

/// Which tiles of the screen aren't what they were.
fn changed(w: usize, a: &[u8], b: &[u8]) -> BTreeSet<(usize, usize)> {
    let mut n = std::collections::BTreeMap::new();
    if a.len() == b.len() {
        for (i, (x, y)) in a.chunks(3).zip(b.chunks(3)).enumerate() {
            if x.iter().zip(y).any(|(p, q)| p.abs_diff(*q) > 12) {
                *n.entry((i % w / TILE, i / w / TILE)).or_insert(0) += 1;
            }
        }
    }
    n.into_iter().filter(|(_, n)| *n > 3).map(|(t, _)| t).collect()
}

/// Where there's something to click: the busiest tile of each part of the screen, not at its top (a window's own buttons close it).
fn places(w: usize, h: usize, d: &[u8]) -> Vec<(usize, usize)> {
    let (cols, rows) = (w / TILE, h / TILE);
    let busy = |x: usize, y: usize| -> usize {
        let light = |x: usize, y: usize| d.get((y * w + x) * 3..(y * w + x) * 3 + 3).map_or(0, |c| c.iter().map(|c| *c as usize).sum::<usize>());
        (0..TILE).flat_map(|b| (1..TILE).map(move |a| (a, b))).filter(|(a, b)| light(x * TILE + a, y * TILE + b).abs_diff(light(x * TILE + a - 1, y * TILE + b)) > 90).count()
    };
    let mut out = vec![];
    for part in 0..16 {
        let (px, py) = (part % 4, part / 4);
        let tiles = (py * rows / 4..(py + 1) * rows / 4).flat_map(|y| (px * cols / 4..(px + 1) * cols / 4).map(move |x| (x, y))).filter(|(_, y)| y * TILE >= 100);
        if let Some((n, x, y)) = tiles.map(|(x, y)| (busy(x, y), x, y)).max().filter(|t| t.0 > 8) {
            out.push((n, x * TILE + TILE / 2, y * TILE + TILE / 2));
        }
    }
    out.sort();
    out.into_iter().rev().take(10).map(|(_, x, y)| (x, y)).collect()
}

impl Screen {
    fn command(&self, c: &[&str]) -> bool {
        let mut x = Command::new(c[0]);
        x.args(&c[1..]).env_clear().env("PATH", "/usr/bin:/bin").env("XDG_RUNTIME_DIR", &self.dir).env("WAYLAND_DISPLAY", &self.wayland).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        as_who(&mut x, self.who).status().is_ok_and(|s| s.success())
    }

    /// The screen as it is now: how wide, and its dots.
    fn dots(&self) -> Option<(usize, usize, Vec<u8>)> {
        let to = self.dir.join("shot.ppm");
        self.command(&["grim", "-t", "ppm", &to.to_string_lossy()]).then_some(())?;
        let d = std::fs::read(&to).ok()?;
        let (mut at, mut n) = (0, vec![]);
        while n.len() < 4 {
            let e = at + d[at..].iter().position(|b| b.is_ascii_whitespace())?;
            n.push(String::from_utf8_lossy(&d[at..e]).into_owned());
            at = e + 1;
        }
        Some((n[1].parse().ok()?, n[2].parse().ok()?, d[at..].to_vec()))
    }

    /// Uses the app a little, as a person would try whether it's alive. First it's left alone until it has settled; what still moves by itself
    /// then (a blinking line, a picture that turns) counts for nothing. Then keys, and clicks where there's something to see: an answer is a
    /// change somewhere else, that comes after the key or the click. A window that asks for a yes to terms is never clicked in: that yes is a person's.
    pub fn use_it(&self) -> serde_json::Value {
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let Some((w, h, mut last)) = self.dots() else { return serde_json::json!({"ok": false, "how": "no picture of it could be made"}) };
        let mut quiet = 0;
        for _ in 0..30 {
            wait(1000);
            let Some((_, _, now)) = self.dots() else { break };
            quiet = if changed(w, &last, &now).is_empty() { quiet + 1 } else { 0 };
            last = now;
            if quiet >= 3 {
                break;
            }
        }
        // where it moves by itself, and beside that
        let mut own = BTreeSet::new();
        for _ in 0..6 {
            wait(700);
            let Some((_, _, now)) = self.dots() else { break };
            for (x, y) in changed(w, &last, &now) {
                own.extend((x.saturating_sub(1)..=x + 1).flat_map(|a| (y.saturating_sub(1)..=y + 1).map(move |b| (a, b))));
            }
            last = now;
        }
        let all = (w / TILE) * (h / TILE);
        if own.len() * 10 > all * 9 {
            return serde_json::json!({"ok": false, "how": "all of it moves by itself, so it can't be told whether it answers"});
        }
        let terms = self.windows().iter().any(|(_, t)| ["terms", "license", "licence", "agreement", "eula"].iter().any(|w| t.to_lowercase().contains(w)));
        let mut ways: Vec<(String, Box<dyn Fn() -> bool + '_>)> = vec![];
        for (how, key) in [("the Tab key", "Tab"), ("the Tab key again", "Tab"), ("the arrow down", "Down")] {
            ways.push((how.into(), Box::new(move || self.command(&["wtype", "-k", key]))));
        }
        ways.push(("typing 7".into(), Box::new(|| self.command(&["wtype", "7"]))));
        if !terms {
            for (x, y) in places(w, h, &last) {
                ways.push((format!("a click at {x}, {y}"), Box::new(move || self.click(x as u32, y as u32, w as u32, h as u32))));
            }
        }
        ways.push(("the Escape key".into(), Box::new(|| self.command(&["wtype", "-k", "Escape"]))));
        for (how, f) in ways {
            let Some((_, _, before)) = self.dots() else { break };
            if !f() {
                continue;
            }
            // (some show an answer and take it away again, some need a moment)
            let mut n = 0;
            for ms in [200, 1300] {
                wait(ms);
                let Some((_, _, now)) = self.dots() else { break };
                n = n.max(changed(w, &before, &now).iter().filter(|t| !own.contains(t)).count());
            }
            if n > 0 {
                return serde_json::json!({"ok": true, "how": how, "tiles": n, "moves_by_itself": own.len()});
            }
        }
        serde_json::json!({"ok": false, "how": if terms { "it asks for a yes to its terms, which a test doesn't give, and answered no key" } else { "it's there, and answered no key and no click" }, "moves_by_itself": own.len()})
    }

    fn click(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        self.press(x, y, w, h, 0x110)
    }

    fn press(&self, x: u32, y: u32, w: u32, h: u32, button: u32) -> bool {
        let go = || -> Option<()> {
            let c = Connection::from_socket(std::os::unix::net::UnixStream::connect(self.dir.join(&self.wayland)).ok()?).ok()?;
            let mut q = c.new_event_queue();
            c.display().get_registry(&q.handle(), ());
            let mut l = List::default();
            q.roundtrip(&mut l).ok()?;
            let p = l.1.as_ref()?.create_virtual_pointer(None, &q.handle(), ());
            let state = wayland_client::protocol::wl_pointer::ButtonState::Pressed;
            for (n, s) in [(0, None), (1, None), (2, Some(state)), (3, Some(wayland_client::protocol::wl_pointer::ButtonState::Released))] {
                match s {
                    None => p.motion_absolute(n * 50, x + n, y, w, h),
                    Some(s) => p.button(n * 50, button, s),
                }
                p.frame();
                q.roundtrip(&mut l).ok()?;
                std::thread::sleep(Duration::from_millis(120));
            }
            std::thread::sleep(Duration::from_millis(500));
            p.destroy();
            q.roundtrip(&mut l).ok().map(|_| ())
        };
        go().is_some()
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
struct List(Vec<(wayland_client::backend::ObjectId, String, String)>, Option<pointers::ZwlrVirtualPointerManagerV1>);

impl Dispatch<wl_registry::WlRegistry, ()> for List {
    fn event(l: &mut Self, r: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, q: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            if interface == manager::ZwlrForeignToplevelManagerV1::interface().name {
                r.bind::<manager::ZwlrForeignToplevelManagerV1, _, _>(name, version.min(3), q, ());
            }
            if interface == pointers::ZwlrVirtualPointerManagerV1::interface().name {
                l.1 = Some(r.bind(name, version.min(2), q, ()));
            }
        }
    }
}
impl Dispatch<pointers::ZwlrVirtualPointerManagerV1, ()> for List {
    fn event(_: &mut Self, _: &pointers::ZwlrVirtualPointerManagerV1, _: pointers::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<pointer::ZwlrVirtualPointerV1, ()> for List {
    fn event(_: &mut Self, _: &pointer::ZwlrVirtualPointerV1, _: pointer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_and_where_to_click() {
        let (w, h) = (400, 300);
        let a = vec![0u8; w * h * 3];
        let mut b = a.clone();
        // a button with stripes, at 200, 200
        for y in 200..220 {
            for x in (200..220).step_by(2) {
                b[(y * w + x) * 3..(y * w + x) * 3 + 3].fill(255);
            }
        }
        assert_eq!(changed(w, &a, &b), BTreeSet::from([(10, 10)]));
        assert!(changed(w, &b, &b).is_empty());
        assert_eq!(places(w, h, &b), [(210, 210)]);
        assert!(places(w, h, &a).is_empty(), "nothing on an empty screen");
        // one dot isn't a change
        let mut c = a.clone();
        c[30] = 255;
        assert!(changed(w, &a, &c).is_empty());
    }
}
