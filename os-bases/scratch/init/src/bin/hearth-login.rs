//! hearth-login: from a started system to someone signed in. A service of hearth-init's (services/login.service), the
//! last one to start. It works out how to draw on this PC's graphics card, then runs greetd (which signs people in,
//! through PAM) with Hearth's login screen, or straight into your desktop when you chose that.
//!
//! It never leaves the PC without a way in. The login screen says when it's really on the screen; if it doesn't within
//! a minute, or the screen stays empty, or greetd keeps ending, the next way is tried: the card's own driver, then drawing on the processor, then
//! a text sign-in. /run/hearth/started-ok is made only for a login screen or a desktop that's really there: it's what
//! makes an update being tried the one that's kept (hearth-init), so a text prompt never counts. A PC that starts straight
//! into Steam's Game Mode counts the same way: gamescope's own picture is looked at (game_screen). gamescope shows nothing, and gives no
//! picture, until Steam has a window, which can take long the first time (it downloads itself): so a Game Mode that has stood for a
//! minute without a break (gamescope running, its display answering, Steam's own program there) counts too (Standing).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use hearth_init::accounts;
use hearth_init::graphics;

fn say(text: &str) {
    println!("[hearth-login] {text}");
}

const CONF: &str = "/run/hearth/greetd.toml";
const ENV: &str = "/run/hearth/graphics.env";
const OK: &str = "/run/hearth/started-ok";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Card,
    Processor,
    Text,
}

impl Way {
    fn next(self) -> Way {
        match self {
            Way::Card => Way::Processor,
            _ => Way::Text,
        }
    }
}

fn card() -> Option<(String, String)> {
    // A card's driver takes a moment after it's loaded (Nvidia's loads its firmware first): wait for one, up to
    // 20 seconds, before settling for the firmware's screen.
    let begun = Instant::now();
    loop {
        let cards = graphics::cards();
        match graphics::pick(&cards) {
            Some((name, driver)) if !graphics::firmware_screen(driver) && !driver.is_empty() => return Some((name.clone(), driver.clone())),
            other if begun.elapsed() > Duration::from_secs(20) => return other.cloned(),
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// What the login screen and the session are told about drawing.
fn drawing(way: Way, driver: &str) -> (String, String) {
    let mut draw = graphics::draw_with(driver);
    // A virtual machine's card draws in 3D when its host lends it a real one (virgl), which only trying shows.
    let virtual_3d = driver == "virtio_gpu" || driver == "virtio-pci";
    if way != Way::Card {
        draw = graphics::software();
    }
    let mut env = String::from("# How to draw on this PC's graphics card, worked out at this start by hearth-login\n");
    if draw.software && !(virtual_3d && way == Way::Card) {
        // wlroots' own drawing on the processor, and Qt's; nothing here needs a graphics driver.
        env.push_str("WLR_RENDERER=pixman\nWLR_RENDERER_ALLOW_SOFTWARE=1\nQT_QUICK_BACKEND=software\nLIBGL_ALWAYS_SOFTWARE=1\nHEARTH_DRAWING=processor\n");
    } else {
        if let Some(m) = draw.mesa.filter(|_| !virtual_3d) {
            env.push_str(&format!("MESA_LOADER_DRIVER_OVERRIDE={m}\n"));
        }
        env.push_str("HEARTH_DRAWING=card\n");
    }
    let words = if virtual_3d && way == Way::Card { "on the virtual machine's card".to_string() } else { draw.words.to_string() };
    (env, words)
}

fn quoted(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

fn config(way: Way, first: Option<&accounts::Person>, installer: bool) -> String {
    let greeter = match way {
        _ if installer => "/usr/libexec/hearth/hearth-greeter-start installer", // the empty screen; installer_app() fills it
        Way::Text => "agreety --cmd '/usr/libexec/nimbus/hearth-session-start nimbus.desktop'",
        _ => "/usr/libexec/hearth/hearth-greeter-start",
    };
    let mut t = format!("# Written by hearth-login at every start\n[terminal]\nvt = 1\n\n[general]\nsource_profile = false\nrunfile = \"/run/hearth/greetd.run\"\n\n[default_session]\ncommand = {}\nuser = \"greeter\"\n", quoted(greeter));
    if let Some(p) = first {
        t.push_str(&format!("\n[initial_session]\ncommand = \"/usr/libexec/nimbus/hearth-session-start nimbus.desktop\"\nuser = {}\n", quoted(&p.name)));
    }
    t
}

fn write(path: &str, text: &str) {
    let tmp = format!("{path}.tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
        say(&format!("couldn't write {path}: {e}"));
    }
}

/// The login screen (or a desktop) says it's there: hearth-greeter-ready, or Mantel's hearth-shell-up, in the runtime
/// folder of whoever shows it.
fn shown() -> Option<(String, PathBuf)> {
    for e in std::fs::read_dir("/run/user").into_iter().flatten().flatten() {
        for (f, what) in [("hearth-greeter-ready", "the login screen"), ("hearth-installer-ready", "the installer"), ("hearth-shell-up", "the desktop")] {
            if e.path().join(f).exists() {
                return Some((what.into(), e.path()));
            }
        }
        // Steam's Game Mode, which has no desktop to say so: nimbus-session is in it, and gamescope runs.
        if e.path().join("hearth-steam-mode.pid").exists() && game_screen(&e.path()).is_some() {
            return Some((GAME_MODE.into(), e.path()));
        }
    }
    None
}

const GAME_MODE: &str = "Game Mode";

/// gamescope's own socket (gamescope-0) in somebody's runtime folder.
fn game_screen(runtime: &Path) -> Option<String> {
    let mut v: Vec<String> = std::fs::read_dir(runtime)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| std::os::unix::fs::FileTypeExt::is_socket(&t)))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.strip_prefix("gamescope-").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())))
        .collect();
    v.sort();
    v.pop()
}

/// What a look at the screen itself says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    /// A picture with something on it.
    Drawn,
    /// A picture of one colour (a black screen).
    Empty,
    /// It couldn't be looked at.
    Unknown,
}

/// Looks at the picture the window manager really put on the screen (grim asks it for the next frame it shows; the picture
/// stays in memory, only its colours are counted). Being told "ready" isn't enough: an update that shows black isn't kept.
fn look(runtime: &Path) -> Look {
    let sockets = std::fs::read_dir(runtime).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("wayland-") && !n.ends_with(".lock"));
    let mut found = Look::Unknown;
    for s in sockets {
        let out = Command::new("/bin/timeout").args(["10", "/bin/grim", "-t", "ppm", "-"]).env("XDG_RUNTIME_DIR", runtime).env("WAYLAND_DISPLAY", &s).stdin(Stdio::null()).stderr(Stdio::null()).output();
        match out {
            Ok(o) if o.status.success() => match look_at(&o.stdout) {
                Look::Drawn => return Look::Drawn,
                other => found = other,
            },
            _ => {}
        }
    }
    found
}

/// How long Game Mode has to have stood, without a break, to count when its picture can't be seen.
const STANDS: Duration = Duration::from_secs(60);

/// Game Mode without a picture of it: the same gamescope running, its display answering and Steam there, at every look.
#[derive(Default)]
struct Standing(Option<(u32, Instant)>);

impl Standing {
    /// One look at it: gamescope's process, whether its display answered, whether Steam is there, and what the picture said. True once
    /// it has stood for STANDS. A picture that's black is something seen: that never counts as standing.
    fn stood(&mut self, now: Instant, gamescope: Option<u32>, answers: bool, steam: bool, seen: Look) -> bool {
        let Some(pid) = gamescope.filter(|_| answers && steam && seen != Look::Empty) else {
            self.0 = None;
            return false;
        };
        match self.0 {
            Some((p, since)) if p == pid => now.duration_since(since) >= STANDS,
            _ => {
                self.0 = Some((pid, now));
                false
            }
        }
    }
}

/// gamescope and Steam among somebody's running programs (ended ones that are still listed don't count): gamescope's number, and
/// whether Steam is there, as its start script or as itself.
fn game_programs(proc: &Path, uid: u32) -> (Option<u32>, bool) {
    use std::os::unix::fs::MetadataExt;
    let (mut gamescope, mut steam) = (None, false);
    for e in std::fs::read_dir(proc).into_iter().flatten().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        if !e.metadata().is_ok_and(|m| m.uid() == uid) {
            continue;
        }
        // "123 (name) S ...": the name can have anything in it, the state comes after its last bracket.
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { continue };
        let Some((name, rest)) = stat.split_once('(').and_then(|(_, r)| r.rsplit_once(')')) else { continue };
        if matches!(rest.trim_start().chars().next(), None | Some('Z' | 'X')) {
            continue;
        }
        match name {
            "gamescope" | "gamescope-wl" => gamescope = Some(gamescope.map_or(pid, |g: u32| g.min(pid))),
            "steam" | "steam.sh" => steam = true,
            _ => {}
        }
    }
    (gamescope, steam)
}

/// The same for Game Mode: gamescope doesn't hand its picture to other programs, it writes one itself when asked. And whether its
/// display answered at all.
fn look_at_game(runtime: &Path) -> (Look, bool) {
    let Some(socket) = game_screen(runtime) else { return (Look::Unknown, false) };
    let file = runtime.join("hearth-look.png");
    // gamescope takes it the next time something on the screen changes: one asked for the last time may have come since.
    let late = std::fs::symlink_metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(10));
    let before = late.then(|| read_theirs(&file).map(|b| look_at_png(&b))).flatten().unwrap_or(Look::Unknown);
    let _ = std::fs::remove_file(&file);
    if before == Look::Drawn {
        return (before, true);
    }
    // (and it draws once more right away: it takes the picture when it draws, and a screen where nothing moves isn't drawn)
    let ctl = |words: &[&std::ffi::OsStr]| Command::new("/bin/timeout").args(["10", "/usr/bin/gamescopectl"]).args(words).env("XDG_RUNTIME_DIR", runtime).env("GAMESCOPE_WAYLAND_DISPLAY", &socket).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let asked = ctl(&["screenshot".as_ref(), file.as_os_str()]).and_then(|_| ctl(&["debug_force_repaint".as_ref()]));
    if !asked.is_ok_and(|s| s.success()) {
        return (Look::Unknown, false);
    }
    // It's written a moment later, by gamescope.
    let begun = Instant::now();
    let mut found = Look::Unknown;
    while begun.elapsed() < Duration::from_secs(5) && found == Look::Unknown {
        std::thread::sleep(Duration::from_millis(200));
        found = read_theirs(&file).map(|b| look_at_png(&b)).unwrap_or(Look::Unknown);
    }
    let _ = std::fs::remove_file(&file);
    (found, true)
}

/// A file in somebody's own folder, read by root: only a plain file (never a link or a pipe), and not a huge one.
fn read_theirs(p: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(p).ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.len() > 64 << 20 {
        return None;
    }
    let mut b = Vec::new();
    f.take(64 << 20).read_to_end(&mut b).ok()?;
    Some(b)
}

/// A PNG as gamescope writes it (8 bits a colour, RGB or RGBA, not interlaced): its colours counted as in look_at. One that
/// isn't whole yet, or isn't like that, can't be judged.
fn look_at_png(png: &[u8]) -> Look {
    use std::io::Read;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Look::Unknown;
    }
    let (mut i, mut head, mut packed, mut whole) = (8, None, Vec::new(), false);
    while i + 12 <= png.len() {
        let n = u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
        let Some(data) = png.get(i + 8..i + 8 + n) else { return Look::Unknown };
        match &png[i + 4..i + 8] {
            b"IHDR" if n == 13 => {
                let at = |k: usize| u32::from_be_bytes([data[k], data[k + 1], data[k + 2], data[k + 3]]) as usize;
                let dots = match (data[8], data[9], data[12]) {
                    (8, 2, 0) => 3,
                    (8, 6, 0) => 4,
                    _ => return Look::Unknown,
                };
                head = Some((at(0), at(4), dots));
            }
            b"IDAT" => packed.extend_from_slice(data),
            b"IEND" => {
                whole = true;
                break;
            }
            _ => {}
        }
        i += 12 + n;
    }
    let Some((w, h, dots)) = head.filter(|(w, h, _)| whole && (1..=16384).contains(w) && (1..=16384).contains(h)) else { return Look::Unknown };
    let row = w * dots;
    let mut rows = flate2::read::ZlibDecoder::new(&packed[..]);
    let (mut before, mut line, mut seen) = (vec![0u8; row], vec![0u8; row + 1], Vec::<[u8; 3]>::new());
    let mut k = 0;
    for _ in 0..h {
        if rows.read_exact(&mut line).is_err() {
            return Look::Unknown;
        }
        let (filter, now) = line.split_at_mut(1);
        for x in 0..row {
            let left = if x >= dots { now[x - dots] } else { 0 };
            let up = before[x];
            let corner = if x >= dots { before[x - dots] } else { 0 };
            let guess = match filter[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => {
                    let p = left as i32 + up as i32 - corner as i32;
                    let (a, b, c) = ((p - left as i32).abs(), (p - up as i32).abs(), (p - corner as i32).abs());
                    if a <= b && a <= c {
                        left
                    } else if b <= c {
                        up
                    } else {
                        corner
                    }
                }
                _ => return Look::Unknown,
            };
            now[x] = now[x].wrapping_add(guess);
        }
        for d in now.chunks_exact(dots) {
            k += 1;
            if k % 101 == 0 && !seen.iter().any(|s| s[..] == d[..3]) {
                seen.push([d[0], d[1], d[2]]);
                if seen.len() >= 8 {
                    return Look::Drawn;
                }
            }
        }
        before.copy_from_slice(now);
    }
    Look::Empty
}

/// A picture (PPM) with fewer than eight colours is a black, or empty, screen: the login screen's background alone has more.
fn look_at(ppm: &[u8]) -> Look {
    // "P6 WIDTH HEIGHT 255" and one white space, then three bytes a dot
    let mut words = 0;
    let mut i = 0;
    while words < 4 && i < ppm.len() {
        while i < ppm.len() && !ppm[i].is_ascii_whitespace() {
            i += 1;
        }
        words += 1;
        i += 1;
    }
    if !ppm.starts_with(b"P6") || i >= ppm.len() {
        return Look::Unknown;
    }
    let mut seen: Vec<&[u8]> = Vec::new();
    for d in ppm[i..].chunks_exact(3).step_by(101) {
        if !seen.contains(&d) {
            seen.push(d);
            if seen.len() >= 8 {
                return Look::Drawn;
            }
        }
    }
    Look::Empty
}

/// The installer (hearth-install-app) on its empty screen. It writes disks, so it's root's; the window manager stays the
/// greeter's account, and root's program is let onto its screen because root may open that account's socket. Only started
/// from the USB stick's start line (hearth.installer=1).
fn installer_app(env: &str, repair: bool) -> Option<Child> {
    let begun = Instant::now();
    let (runtime, display) = loop {
        let found = std::fs::read_dir("/run/user").into_iter().flatten().flatten().find_map(|e| {
            let d = std::fs::read_to_string(e.path().join("hearth-stage-display")).ok()?;
            Some((e.path(), d.trim().to_string()))
        });
        match found {
            Some(f) => break f,
            None if begun.elapsed() > Duration::from_secs(40) => return None,
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let own = "/run/hearth/installer";
    let _ = std::fs::create_dir_all(own);
    let _ = std::fs::set_permissions(own, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    // Hearth Recovery's screen (os/recovery/src/ui) in its place, with this Hearth's own engine (hearth-recovery).
    let recovery = repair || std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "hearth.recovery=1");
    let mut c = Command::new(if recovery { "/bin/quickshell" } else { "/bin/hearth-install-app" });
    if recovery {
        c.args(["-p", "/usr/share/hearth-recovery/ui"]);
    }
    c.env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").env("HOME", own).env("LANG", "en_US.UTF-8").env("XDG_RUNTIME_DIR", own).env("WAYLAND_DISPLAY", runtime.join(display)).env("XDG_SESSION_TYPE", "wayland").env("HEARTH_SOUND", &runtime).env("HEARTH_KEYS", runtime.join("stage/environment")).stdin(Stdio::null());
    if recovery {
        c.env("HEARTH_RECOVERY_BIN", "/bin/hearth-recovery").env("QT_QPA_PLATFORM", "wayland").env("QT_WAYLAND_DISABLE_WINDOWDECORATION", "1").env("QT_QUICK_BACKEND", "software");
    }
    for (k, v) in env.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')) {
        c.env(k, v);
    }
    if env.contains("HEARTH_DRAWING=processor") {
        c.env("ICED_BACKEND", "tiny-skia");
    }
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/installer.log") {
        if let Ok(g) = f.try_clone() {
            c.stdout(f).stderr(g);
        }
    }
    match c.spawn() {
        Ok(c) => {
            // It has a moment to open its window; then the screen is looked at like any other.
            std::thread::sleep(Duration::from_secs(3));
            let _ = std::fs::write(runtime.join("hearth-installer-ready"), "");
            Some(c)
        }
        Err(e) => {
            say(&format!("couldn't start the installer: {e}"));
            None
        }
    }
}

/// What the installer's first page was asked for when it closed: "try" (this stick's own desktop) or "repair". Asked once.
fn handed_over() -> Option<String> {
    let f = "/run/hearth/installer/next";
    let t = std::fs::read_to_string(f).ok()?;
    let _ = std::fs::remove_file(f);
    Some(t.trim().to_string()).filter(|t| t == "try" || t == "repair")
}

/// The start-up picture behind each window manager that starts (hearth-splash desktop), so the screen isn't black while the login
/// screen or the desktop loads on it. It ends by itself once that's up.
struct Behind(std::sync::Arc<std::sync::Mutex<Vec<Child>>>);

impl Behind {
    fn start(on: bool) -> Behind {
        let running = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Child>::new()));
        let mine = running.clone();
        if on {
            std::thread::spawn(move || {
                let mut seen = Vec::new();
                let mut news = News::new(Path::new("/run/user"));
                loop {
                    for s in sockets(Path::new("/run/user")) {
                        let id = std::fs::metadata(&s).map(|m| (std::os::unix::fs::MetadataExt::dev(&m), std::os::unix::fs::MetadataExt::ino(&m))).ok();
                        if id.is_none() || seen.contains(&id) {
                            continue;
                        }
                        seen.push(id);
                        if let Ok(c) = Command::new("/bin/hearth-splash").arg("desktop").arg(&s).stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
                            mine.lock().unwrap_or_else(|e| e.into_inner()).push(c);
                        }
                    }
                    mine.lock().unwrap_or_else(|e| e.into_inner()).retain_mut(|c| matches!(c.try_wait(), Ok(None)));
                    news.wait();
                }
            });
        }
        Behind(running)
    }

    /// Takes it away now.
    fn clear(&self) {
        for mut c in self.0.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Says when there may be a new screen: the kernel tells (inotify) when somebody's runtime folder comes or goes and when a wayland- socket is made
/// in one. Then it's looked at every 60 ms for a few seconds (the folder is mounted a moment after it's made), and otherwise once a second:
/// sixteen looks a second for as long as the PC was on was the second busiest thing at rest.
struct News {
    fd: i32,
    dir: PathBuf,
    until: Instant,
}

impl News {
    const OFTEN: Duration = Duration::from_millis(60);
    const LATELY: Duration = Duration::from_secs(5);

    fn new(dir: &Path) -> News {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        News { fd, dir: dir.into(), until: Instant::now() + News::LATELY }
    }

    /// (asked again each time: a folder that's there already, or has another one mounted on it by now)
    fn watch(&self) -> bool {
        let one = |p: &Path| {
            use std::os::unix::ffi::OsStrExt;
            std::ffi::CString::new(p.as_os_str().as_bytes()).is_ok_and(|c| unsafe { libc::inotify_add_watch(self.fd, c.as_ptr(), libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE) } >= 0)
        };
        let all = one(&self.dir);
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            one(&e.path());
        }
        all
    }

    /// Whether what the kernel said is about a screen: a person's folder (a number), or a wayland- socket.
    fn matters(told: &[u8]) -> bool {
        let mut at = 0;
        while let Some(head) = told.get(at..at + 16) {
            let len = u32::from_ne_bytes([head[12], head[13], head[14], head[15]]) as usize;
            let name = told.get(at + 16..at + 16 + len).unwrap_or_default();
            if name.starts_with(b"wayland-") || name.first().is_some_and(u8::is_ascii_digit) || len == 0 {
                return true;
            }
            at += 16 + len;
        }
        false
    }

    /// Until it's time to look again.
    fn wait(&mut self) {
        // (without the kernel's word it's looked at as often as ever)
        if self.fd < 0 || !self.watch() || Instant::now() < self.until {
            return std::thread::sleep(News::OFTEN);
        }
        let end = Instant::now() + Duration::from_secs(1);
        loop {
            let mut p = libc::pollfd { fd: self.fd, events: libc::POLLIN, revents: 0 };
            let left = end.saturating_duration_since(Instant::now()).as_millis() as i32;
            if left == 0 || unsafe { libc::poll(&mut p, 1, left) } <= 0 {
                return;
            }
            let mut b = [0u8; 4096];
            let n = unsafe { libc::read(self.fd, b.as_mut_ptr().cast(), b.len()) };
            if n <= 0 || News::matters(&b[..n as usize]) {
                self.until = Instant::now() + News::LATELY;
                return;
            }
        }
    }
}

impl Drop for News {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}

/// The Wayland sockets in everybody's runtime folders.
fn sockets(users: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(users).into_iter().flatten().flatten().flat_map(|u| std::fs::read_dir(u.path()).into_iter().flatten().flatten()).filter(|e| std::os::unix::fs::FileTypeExt::is_socket(&match e.file_type() { Ok(t) => t, Err(_) => return false }) && e.file_name().to_string_lossy().starts_with("wayland-")).map(|e| e.path()).collect();
    v.sort();
    v
}

/// There while the stick's own desktop is up after "Try it first" in the installer: hearth-drives goes by it too.
const TRYING: &str = "/run/hearth/trying";

/// Marks left by the try before don't count.
fn forget() {
    for e in std::fs::read_dir("/run/user").into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(e.path().join("hearth-greeter-ready"));
        let _ = std::fs::remove_file(e.path().join("hearth-installer-ready"));
        let _ = std::fs::remove_file(e.path().join("hearth-stage-display"));
    }
}

fn signed_in() -> bool {
    signed_in_at(Path::new("/run/systemd/sessions"))
}

/// (logind also keeps a pipe beside each session's file, NAME.ref: reading one waits until the session ends.)
fn signed_in_at(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).any(|e| {
        let t = std::fs::read_to_string(e.path()).unwrap_or_default();
        t.lines().any(|l| l == "CLASS=user") && t.lines().any(|l| l == "STATE=active" || l == "STATE=online" || l == "ACTIVE=1")
    })
}

/// While this PC has no account: answers the first start's page (hearth-people first, as root). Only the greeter's account
/// can open the socket, and it's gone once there's someone.
fn first_start() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    let path = accounts::FIRST_SOCKET;
    let _ = std::fs::remove_file(path);
    if !accounts::people(Path::new("/etc")).is_empty() {
        return;
    }
    say("nobody has an account on this PC yet: the first start's page");
    let listener = match std::os::unix::net::UnixListener::bind(path) {
        Ok(l) => l,
        Err(e) => return say(&format!("the first start's page can't make an account ({path}: {e})")),
    };
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    if let Some(g) = accounts::lookup("greeter") {
        let _ = std::os::unix::fs::chown(path, Some(g.uid), Some(g.gid));
    }
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let mut line = String::new();
            if BufReader::new((&s).take(64 << 10)).read_line(&mut line).is_err() {
                continue;
            }
            let out = Command::new("/bin/hearth-people").arg("first").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().and_then(|mut c| {
                if let Some(mut i) = c.stdin.take() {
                    i.write_all(line.as_bytes())?;
                }
                c.wait_with_output()
            });
            let (ok, text) = match out {
                Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string()),
                Err(e) => (false, serde_json::json!({"error": format!("The account couldn't be made ({e}).")}).to_string()),
            };
            let _ = (&s).write_all(format!("{text}\n").as_bytes());
            if ok {
                say("the first account was made");
                let _ = std::fs::remove_file(path);
                return;
            }
        }
    });
}

fn stop(mut c: Child) {
    unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(5) {
        if !matches!(c.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.kill();
    let _ = c.wait();
}

fn main() {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let has = |w: &str| cmdline.split_whitespace().any(|x| x == w);
    if has("hearth.test=1") && !has("hearth.test.login=1") {
        say("a test start: no login screen");
        return;
    }
    if has("hearth.test.noscreen=1") {
        // (tests.d/76: a start where nothing ever gets to the screen; its logs have to be on the stick all the same)
        say("a test: nothing comes to the screen");
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
    let greetd = ["/usr/bin/greetd", "/bin/greetd"].into_iter().find(|p| Path::new(p).exists());
    let Some(greetd) = greetd else {
        say("greetd isn't in this system: nobody can sign in");
        return;
    };
    let _ = std::fs::create_dir_all("/run/hearth");
    let mut installer = has("hearth.installer=1") || has("hearth.recovery=1");
    let mut repair = false;
    let card = card();
    let driver = card.as_ref().map(|c| c.1.clone()).unwrap_or_default();
    let mut way = match &card {
        None => Way::Text,
        Some(_) if has("hearth.safe=1") => Way::Processor,
        Some((_, d)) if graphics::firmware_screen(d) => Way::Processor,
        Some(_) => Way::Card,
    };
    if way == Way::Processor {
        // nimbus-session's own safe start (stock labwc, no Firebox) goes by this file.
        write("/run/hearth/safe-graphics", "1\n");
    }
    match &card {
        Some((n, d)) => say(&format!("the screen is {n} (driver: {})", if d.is_empty() { "none" } else { d })),
        None => say("no screen here (no graphics card and no firmware screen): a text sign-in"),
    }
    let _ = std::fs::remove_file("/run/hearth/greetd.run");
    if !installer {
        first_start();
    }
    // The login screen writes its own messages there.
    if let Some(g) = accounts::lookup("greeter") {
        let _ = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/greeter.log");
        let _ = std::os::unix::fs::chown("/run/log/greeter.log", Some(g.uid), Some(g.gid));
    }
    let mut quick = 0;
    let behind = Behind::start(way != Way::Text);
    loop {
        let (env, words) = drawing(way, &driver);
        write(ENV, &env);
        // Signed in by itself once a start (greetd keeps that in its run file): signing out shows the login screen.
        let auto = if installer || way == Way::Text { None } else { accounts::auto_sign_in(Path::new("/etc")) };
        write(CONF, &config(way, auto.as_ref(), installer));
        forget();
        // The start-up picture goes by itself when a window manager takes the screen, and has one of its own there until the
        // login screen (or the desktop) is up. Text can't be read behind it.
        behind.clear();
        if way == Way::Text {
            let _ = Command::new("/bin/pkill").args(["-x", "hearth-splash"]).stderr(Stdio::null()).status();
        }
        say(&match (way, &auto) {
            (Way::Text, _) => "a text sign-in".to_string(),
            (_, _) if installer => format!("the installer, drawn {words}"),
            (_, Some(p)) => format!("signing {} in, drawn {words}", p.name),
            _ => format!("the login screen, drawn {words}"),
        });
        let begun = Instant::now();
        let mut child = match Command::new(greetd).args(["--config", CONF]).stdin(Stdio::null()).spawn() {
            Ok(c) => c,
            Err(e) => {
                say(&format!("couldn't start greetd: {e}"));
                std::thread::sleep(Duration::from_secs(5));
                quick += 1;
                if quick > 5 {
                    return;
                }
                continue;
            }
        };
        let mut app = if installer && way != Way::Text { installer_app(&env, repair) } else { None };
        // up: there, and nothing says otherwise. looked: the screen itself has been seen to have something on it.
        let (mut up, mut looked, mut empty_since) = (false, Path::new(OK).exists(), None::<Instant>);
        let mut standing = Standing::default();
        let mut tried = false;
        let mut there = begun; // the last time something said it's on the screen
        let why = loop {
            if let Ok(Some(st)) = child.try_wait() {
                break format!("greetd ended ({st})");
            }
            if let Some(a) = &mut app {
                if let Ok(Some(st)) = a.try_wait() {
                    match handed_over().as_deref() {
                        Some("try") => {
                            // The stick's own desktop, as from its start menu. The PC's own drives stay locked (keep.rs).
                            let _ = std::fs::write(TRYING, "");
                            installer = false;
                            app = None;
                            first_start();
                            stop(child);
                            tried = true;
                            break "Try was picked".into();
                        }
                        next => {
                            if next == Some("repair") {
                                say("Repair was picked");
                            } else {
                                say(&format!("the installer closed ({st}): opening it again"));
                            }
                            // (closed while repairing: the installer's first page is there again)
                            repair = next == Some("repair");
                            std::thread::sleep(Duration::from_secs(1));
                            app = installer_app(&env, repair);
                        }
                    }
                }
            }
            if way != Way::Text && (!up || !looked) {
                if let Some((what, runtime)) = shown() {
                    there = Instant::now();
                    if !up {
                        up = true;
                        quick = 0;
                        say(&format!("{what} says it's ready after {} s", begun.elapsed().as_secs()));
                    }
                    if !looked {
                        behind.clear(); // what's looked at is what's there, not the picture behind it
                        let game = what == GAME_MODE;
                        let (seen, answers) = if game { look_at_game(&runtime) } else { (look(&runtime), true) };
                        if game && seen != Look::Drawn {
                            use std::os::unix::fs::MetadataExt;
                            let (gamescope, steam) = std::fs::metadata(&runtime).map(|m| game_programs(Path::new("/proc"), m.uid())).unwrap_or((None, false));
                            if standing.stood(Instant::now(), gamescope, answers, steam, seen) {
                                looked = true;
                                say(&format!("{what} has stood for {} s with Steam in it, though its picture couldn't be seen: this start counts", STANDS.as_secs()));
                                write(OK, &format!("{what}, running for {} s, not seen\n", STANDS.as_secs()));
                                continue;
                            }
                        }
                        if game && seen != Look::Drawn {
                            // (each look has gamescope write a picture: not four a second while Steam loads)
                            std::thread::sleep(Duration::from_secs(2));
                        }
                        match seen {
                            Look::Drawn => {
                                looked = true;
                                say(&format!("{what} is on the screen after {} s", begun.elapsed().as_secs()));
                                write(OK, &format!("{what}\n"));
                                hearth_init::files::mark(&format!("{what} is on the screen"));
                            }
                            Look::Empty => {
                                let since = *empty_since.get_or_insert_with(Instant::now);
                                if since.elapsed() > Duration::from_secs(45) && !signed_in() {
                                    up = false;
                                    stop(child);
                                    break format!("{what} says it's ready, but the screen is empty");
                                }
                            }
                            Look::Unknown => {
                                if empty_since.is_none() {
                                    empty_since = Some(Instant::now());
                                    say("the screen can't be looked at yet: this start isn't counted as a good one until it can");
                                }
                            }
                        }
                    }
                } else if nothing_too_long(there.elapsed(), signed_in()) {
                    stop(child);
                    break "nothing was on the screen in time".into();
                }
            }
            std::thread::sleep(Duration::from_millis(if up && looked { 1000 } else { 250 }));
        };
        if let Some(mut a) = app.take() {
            let _ = a.kill();
            let _ = a.wait();
        }
        if PathBuf::from("/run/hearth/stopping").exists() {
            return;
        }
        if tried {
            say(&why);
            quick = 0;
            continue;
        }
        if !up || begun.elapsed() < Duration::from_secs(20) {
            quick += 1;
        }
        for l in tail("/run/log/greeter.log", 12) {
            say(&format!("  {l}"));
        }
        if way != Way::Text && (!up || quick >= 3) {
            way = way.next();
            quick = 0;
            if way == Way::Processor {
                write("/run/hearth/safe-graphics", "1\n");
            }
            say(&format!("{why}: trying another way ({})", if way == Way::Text { "a text sign-in" } else { "drawing on the processor" }));
        } else {
            say(&format!("{why}: starting it again"));
            std::thread::sleep(Duration::from_millis(500 * (1 + quick.min(20))));
        }
    }
}

/// Nothing has been on the screen for so long that this way of drawing doesn't work. Counted from when something last was: going from Game
/// Mode to the desktop leaves the screen empty for a few seconds, however long ago the start was.
fn nothing_too_long(empty: Duration, signed_in: bool) -> bool {
    empty > Duration::from_secs(if signed_in { 150 } else { 60 })
}

fn tail(p: &str, n: usize) -> Vec<String> {
    let t = String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    let l: Vec<&str> = t.lines().collect();
    l[l.len().saturating_sub(n)..].iter().map(|s| s.chars().take(300).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_screen_is_seen_at_once_and_nothing_is_done_in_between() {
        let d = std::env::temp_dir().join(format!("hearth-login-news-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("1000")).unwrap();
        let mut n = News::new(&d);
        assert!(n.fd >= 0);
        // the first seconds: looked at often
        let t = Instant::now();
        n.wait();
        assert!(t.elapsed() < Duration::from_millis(500));
        // quiet: once a second, whatever else is made there
        n.until = Instant::now();
        std::fs::write(d.join("1000/bus"), "").unwrap();
        n.wait();
        n.until = Instant::now();
        std::fs::write(d.join("1000/hearth-shell-up"), "").unwrap();
        let t = Instant::now();
        n.wait();
        assert!(t.elapsed() >= Duration::from_millis(900), "{:?}", t.elapsed());
        // a screen: at once, and looked at often from then on; a new person's folder too
        for make in ["1000/wayland-0", "1001"] {
            n.until = Instant::now();
            let p = d.join(make);
            let made = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                if p.ends_with("1001") { std::fs::create_dir(&p).unwrap() } else { drop(std::os::unix::net::UnixListener::bind(&p).unwrap()) }
            });
            let t = Instant::now();
            n.wait();
            assert!(t.elapsed() < Duration::from_millis(800), "{make}: {:?}", t.elapsed());
            assert!(n.until > Instant::now(), "{make}");
            made.join().unwrap();
        }
        drop(n);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn it_always_gets_to_a_way_in() {
        assert_eq!(Way::Card.next().next(), Way::Text);
        assert_eq!(Way::Text.next(), Way::Text);
    }

    #[test]
    fn game_mode_counts_when_it_stands_and_only_then() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let u = Look::Unknown;
        // Steam downloading itself for minutes, nothing to see yet
        let mut g = Standing::default();
        assert!(!g.stood(at(0), Some(7), true, true, u) && !g.stood(at(59), Some(7), true, true, u));
        assert!(g.stood(at(60), Some(7), true, true, u));
        // no Steam, a display that doesn't answer, no gamescope: never, however long
        for (pid, answers, steam) in [(Some(7), true, false), (Some(7), false, true), (None, true, true)] {
            let mut g = Standing::default();
            assert!((0..100).all(|i| !g.stood(at(i * 10), pid, answers, steam, u)), "{pid:?} {answers} {steam}");
        }
        // a black picture was seen: that isn't "couldn't be seen"
        let mut g = Standing::default();
        assert!((0..100).all(|i| !g.stood(at(i * 10), Some(7), true, true, Look::Empty)));
        // gamescope starting again and again, and any break, begin the minute again
        let mut g = Standing::default();
        assert!((0..100).all(|i| !g.stood(at(i * 10), Some(7 + i as u32 / 5), true, true, u)));
        let mut g = Standing::default();
        assert!(!g.stood(at(0), Some(7), true, true, u) && !g.stood(at(50), Some(7), false, true, u));
        assert!(!g.stood(at(61), Some(7), true, true, u) && !g.stood(at(120), Some(7), true, true, u) && g.stood(at(121), Some(7), true, true, u));
    }

    #[test]
    fn gamescope_and_steam_among_the_programs() {
        use std::os::unix::fs::MetadataExt;
        let d = std::env::temp_dir().join(format!("hearth-login-proc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |pid: u32, stat: &str| {
            std::fs::create_dir_all(d.join(pid.to_string())).unwrap();
            std::fs::write(d.join(pid.to_string()).join("stat"), stat).unwrap();
        };
        put(1, "1 (sh) S 0");
        put(30, "30 (gamescopereaper) S 1");
        put(31, "31 (hearth-steam) S 1");
        let me = std::fs::metadata(&d).unwrap().uid();
        assert_eq!(game_programs(&d, me), (None, false), "gamescope's helper isn't gamescope, Hearth's isn't Steam");
        put(40, "40 (gamescope-wl) S 1");
        put(41, "41 (steam) Z 40");
        assert_eq!(game_programs(&d, me), (Some(40), false), "a Steam that ended isn't there");
        put(42, "42 (steam.sh) S 40");
        assert_eq!(game_programs(&d, me), (Some(40), true));
        assert_eq!(game_programs(&d, me + 1), (None, false), "somebody else's don't count");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn leaving_game_mode_isnt_an_empty_screen() {
        // Ten minutes of Game Mode, then two seconds before the desktop is up: never the end of the session.
        let start = Instant::now();
        let there = start + Duration::from_secs(600);
        assert!(!nothing_too_long((there + Duration::from_secs(2)).duration_since(there), true));
        assert!(nothing_too_long((there + Duration::from_secs(2)).duration_since(start), true), "what counting from the start did");
        assert!(nothing_too_long(Duration::from_secs(61), false) && !nothing_too_long(Duration::from_secs(61), true));
    }

    #[test]
    fn greetds_settings() {
        let p = accounts::Person { name: "chris".into(), uid: 1000, gid: 1000, full: String::new(), home: "/home/chris".into(), shell: "/bin/bash".into(), groups: vec![] };
        let c = config(Way::Card, Some(&p), false);
        assert!(c.contains("[initial_session]") && c.contains("user = \"chris\"") && c.contains("user = \"greeter\""), "{c}");
        assert!(!config(Way::Card, None, false).contains("initial_session"));
        assert!(config(Way::Text, None, false).contains("agreety"));
        let i = config(Way::Card, None, true);
        assert!(i.contains("hearth-greeter-start installer") && !i.contains("root"), "the installer's window manager isn't root: {i}");
    }

    #[test]
    fn only_wayland_sockets_get_the_picture() {
        let d = std::env::temp_dir().join(format!("hearth-login-sockets-{}", std::process::id()));
        std::fs::create_dir_all(d.join("1000")).unwrap();
        std::fs::write(d.join("1000/wayland-0.lock"), "").unwrap();
        std::fs::write(d.join("1000/wayland-1"), "a file, not a socket").unwrap();
        let _bus = std::os::unix::net::UnixListener::bind(d.join("1000/bus")).unwrap();
        assert!(sockets(&d).is_empty());
        let _w = std::os::unix::net::UnixListener::bind(d.join("1000/wayland-0")).unwrap();
        assert_eq!(sockets(&d), vec![d.join("1000/wayland-0")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn logind_pipes_are_left_alone() {
        let d = std::env::temp_dir().join(format!("hearth-login-sessions-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = std::ffi::CString::new(d.join("c1.ref").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(p.as_ptr(), 0o600) }, 0);
        // held open for writing, as logind does: reading it would never end
        let _held = std::fs::OpenOptions::new().read(true).write(true).open(d.join("c1.ref")).unwrap();
        std::fs::write(d.join("c1"), "CLASS=greeter\nSTATE=active\n").unwrap();
        assert!(!signed_in_at(&d));
        std::fs::write(d.join("2"), "CLASS=user\nSTATE=active\n").unwrap();
        assert!(signed_in_at(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_black_screen_isnt_a_login_screen() {
        let pic = |f: &dyn Fn(usize) -> u8| [b"P6\n64 64\n255\n".to_vec(), (0..64 * 64).flat_map(|i| [f(i), f(i), f(i)]).collect()].concat();
        assert_eq!(look_at(&pic(&|_| 0)), Look::Empty);
        assert_eq!(look_at(&pic(&|i| if i > 2000 { 30 } else { 0 })), Look::Empty);
        assert_eq!(look_at(&pic(&|i| (i / 64) as u8)), Look::Drawn);
        assert_eq!(look_at(b""), Look::Unknown);
        assert_eq!(look_at(b"not a picture at all"), Look::Unknown);
    }

    /// A PNG of `w` x `h` with a filter kind on every row, made the way the format says.
    fn png(w: usize, h: usize, dots: usize, filter: u8, f: &dyn Fn(usize, usize) -> u8) -> Vec<u8> {
        use std::io::Write;
        let raw: Vec<Vec<u8>> = (0..h).map(|y| (0..w).flat_map(|x| vec![f(x, y); dots]).collect()).collect();
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        for y in 0..h {
            z.write_all(&[filter]).unwrap();
            for x in 0..w * dots {
                let left = if x >= dots { raw[y][x - dots] } else { 0 };
                let up = if y > 0 { raw[y - 1][x] } else { 0 };
                let corner = if x >= dots && y > 0 { raw[y - 1][x - dots] } else { 0 };
                let paeth = {
                    let p = left as i32 + up as i32 - corner as i32;
                    [left, up, corner].into_iter().min_by_key(|v| (p - *v as i32).abs()).unwrap()
                };
                let guess = [0, left, up, ((left as u16 + up as u16) / 2) as u8, paeth][filter as usize];
                z.write_all(&[raw[y][x].wrapping_sub(guess)]).unwrap();
            }
        }
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut part = |kind: &[u8], data: &[u8]| {
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(kind);
            out.extend(data);
            out.extend([0u8; 4]);
        };
        part(b"IHDR", &[&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes()[..], &[8, if dots == 4 { 6 } else { 2 }, 0, 0, 0]].concat());
        part(b"IDAT", &z.finish().unwrap());
        part(b"IEND", &[]);
        out
    }

    #[test]
    fn game_modes_picture_is_looked_at() {
        for filter in 0..5 {
            for dots in [3, 4] {
                assert_eq!(look_at_png(&png(64, 64, dots, filter, &|_, _| 7)), Look::Empty, "one colour, filter {filter}");
                assert_eq!(look_at_png(&png(64, 64, dots, filter, &|x, _| if x > 30 { 200 } else { 0 })), Look::Empty, "two, filter {filter}");
                assert_eq!(look_at_png(&png(64, 64, dots, filter, &|x, y| (x * 3 + y) as u8)), Look::Drawn, "many, filter {filter}");
            }
        }
        let p = png(64, 64, 4, 1, &|x, y| (x * 3 + y) as u8);
        assert_eq!(look_at_png(&p[..p.len() / 2]), Look::Unknown, "half written");
        assert_eq!(look_at_png(b""), Look::Unknown);
    }

    #[test]
    fn only_gamescopes_own_socket_is_game_mode() {
        let d = std::env::temp_dir().join(format!("hearth-login-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("gamescope-0"), "a file").unwrap();
        std::fs::write(d.join("gamescope-0.lock"), "").unwrap();
        let _w = std::os::unix::net::UnixListener::bind(d.join("wayland-0")).unwrap();
        assert_eq!(game_screen(&d), None);
        let _g = std::os::unix::net::UnixListener::bind(d.join("gamescope-1")).unwrap();
        assert_eq!(game_screen(&d).as_deref(), Some("gamescope-1"));
        let link = d.join("link.png");
        std::os::unix::fs::symlink("/etc/passwd", &link).unwrap();
        assert!(read_theirs(&link).is_none(), "a link isn't followed");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_processor_draws_when_the_card_cant() {
        assert!(drawing(Way::Card, "amdgpu").0.contains("MESA_LOADER_DRIVER_OVERRIDE=zink"));
        assert!(!drawing(Way::Card, "i915").0.contains("pixman"));
        assert!(drawing(Way::Processor, "i915").0.contains("WLR_RENDERER=pixman"));
        assert!(!drawing(Way::Card, "virtio_gpu").0.contains("pixman") && !drawing(Way::Card, "virtio_gpu").0.contains("kms_swrast"));
    }
}
