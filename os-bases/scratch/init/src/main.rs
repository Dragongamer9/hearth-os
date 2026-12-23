//! hearth-init: the first program the kernel starts (PID 1) in the from-scratch Hearth base, on the Linux kernel.
//!
//! It mounts the system folders, names the computer, says it's up, then either runs the start-up checks and turns
//! the machine off (`hearth.test=1` on the kernel's command line, for the build machines) or gives a simple prompt.
//! It reaps finished programs, as PID 1 must. If anything it needs is missing it says what and keeps going: PID 1
//! must never exit, or the kernel stops.

use hearth_init::{crash, early, files, graphics, layout, modules, services, slots, state, watchdog};

use std::ffi::CString;
use std::io::{BufRead, Write};
use std::process::Command;

fn say(text: &str) {
    // The console (the kernel gives PID 1 the console as stdout), and the log.
    println!("[hearth-init] {text}");
    let _ = std::io::stdout().flush();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/hearth-init.log") {
        let _ = writeln!(f, "{text}");
    }
}

/// After starting: keeps an update once Hearth is on the screen, reports one that didn't start (early.rs).
fn check_slot(test: bool) {
    let Some(entry) = slots::running(&read("/proc/cmdline")) else {
        say("started without a slot (from a start-up image): nothing to keep");
        return;
    };
    early::confirm_when_up(entry, test, say);
}

fn mount(source: &str, target: &str, kind: &str, flags: libc::c_ulong) -> bool {
    let _ = std::fs::create_dir_all(target);
    let (s, t, k) = (CString::new(source).unwrap(), CString::new(target).unwrap(), CString::new(kind).unwrap());
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), k.as_ptr(), flags, std::ptr::null()) };
    if r != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EBUSY) {
            say(&format!("couldn't mount {kind} on {target}: {e}"));
            return false;
        }
    }
    true
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// Runs a program and shows what it printed.
fn run(program: &str, args: &[&str]) -> bool {
    match Command::new(program).args(args).output() {
        Ok(out) => {
            for line in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
                say(&format!("  {line}"));
            }
            out.status.success()
        }
        Err(e) => {
            say(&format!("couldn't run {program}: {e}"));
            false
        }
    }
}

/// Collects finished programs that aren't ours to watch, so they don't pile up (PID 1's job). Our own services are
/// collected by the service manager.
fn reap() {
    // Only programs whose parent was lost (they became PID 1's) and have finished: waitid with WNOWAIT first, so a
    // service the manager is watching is left for it.
    loop {
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let r = unsafe { libc::waitid(libc::P_ALL, 0, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) };
        let pid = unsafe { info.si_pid() };
        if r != 0 || pid == 0 {
            break;
        }
        if WATCHED.with(|w| w.borrow().contains(&(pid as u32))) {
            break;
        }
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) };
    }
}

thread_local! {
    /// Process numbers the service manager (or the console shell) is watching.
    static WATCHED: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn watch(pids: impl Iterator<Item = u32>) {
    WATCHED.with(|w| *w.borrow_mut() = pids.collect());
}

/// Before the power goes: this start ended properly, and nothing is left half written on a disk.
fn last_things() {
    watchdog::stopping();
    crash::mark_clean();
    state::unmount_all();
}

fn restart() -> ! {
    say("restarting");
    last_things();
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_AUTOBOOT);
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

/// The build machines' update test: the new system on a second disk (hearth.test.update=/dev/vdb).
fn test_update(dev: &str) -> bool {
    mount(dev, "/run/update", "ext4", libc::MS_RDONLY);
    say(&format!("$ hearth-update apply (from {dev})"));
    let ok = run("/bin/hearth-update", &["apply", "/run/update/system.sqfs", "/run/update/linux.efi"]);
    ok && run("/bin/hearth-update", &["status"])
}

fn power_off() -> ! {
    say("turning off");
    last_things();
    unsafe {
        libc::sync();
        libc::reboot(libc::RB_POWER_OFF);
    }
    // reboot() only returns if it failed; PID 1 must not exit.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

/// The drivers for what's in the PC (modules.rs), before the disks, the desktop and the services: graphics card,
/// Wi-Fi, sound, pads. A driver that fails is said and skipped; Hearth starts without it.
fn drivers() {
    load_drivers();
    // For hearth-devices, which says when everything is ready to use.
    let _ = std::fs::write("/run/hearth/drivers-loaded", "");
    files::mark("drivers loaded");
}

fn load_drivers() {
    let Some(ix) = modules::Index::load() else {
        say("drivers: this kernel has none to load (all built in)");
        return;
    };
    let t = std::time::Instant::now();
    let r = modules::coldplug(&ix);
    // What's in this PC, for Send logs and devices/parts.
    let _ = std::fs::write("/run/log/parts.txt", modules::modaliases(std::path::Path::new("/sys/devices")).join("\n") + "\n");
    say(&format!("drivers: loaded {} in {} ms{}", r.loaded.len(), t.elapsed().as_millis(), if r.loaded.is_empty() { String::new() } else { format!(": {}", r.loaded.join(", ")) }));
    for p in &r.problems {
        say(&format!("drivers: couldn't load {p}"));
    }
}

fn checks(manager: &mut services::Manager, kept: &layout::Kept) -> bool {
    let mut ok = true;
    say("start-up checks:");
    // Drivers Hearth loaded itself: the build machine's virtual sound card (snd_hda_intel) and network card
    // (e1000e) are drivers here, not built in, so finding both loaded shows the loader works.
    if read("/proc/cmdline").contains("hearth.test.drivers=1") {
        let want = ["snd_hda_intel", "e1000e"];
        let have: Vec<&str> = want.iter().copied().filter(|m| modules::loaded(m)).collect();
        // the sound driver sets its card up in the background: up to 10 s for it to appear
        let mut sound = false;
        for _ in 0..50 {
            sound = std::path::Path::new("/sys/class/sound/card0").exists();
            if sound {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        say(&format!("drivers loaded by Hearth: {} of {} ({}), a sound card {}", have.len(), want.len(), have.join(", "), if sound { "is there" } else { "isn't there" }));
        if have.len() == want.len() && sound {
            say("DRIVERS-OK");
        } else {
            ok = false;
        }
    }
    say(&format!("kernel {}", read("/proc/sys/kernel/osrelease")));
    say(&format!("this computer is called {}", read("/proc/sys/kernel/hostname")));
    let mem = read("/proc/meminfo").lines().next().unwrap_or("").to_string();
    say(&format!("memory: {mem}"));
    // The basic commands are uutils (Rust): one program, many names.
    for (prog, args) in [("/bin/ls", vec!["/"]), ("/bin/uname", vec!["-a"]), ("/bin/echo", vec!["the basic commands are Rust (uutils)"]), ("/bin/df", vec!["-h", "/tmp"])] {
        say(&format!("$ {} {}", prog, args.join(" ")));
        ok &= run(prog, &args);
    }
    // Hearth (C:): only Users, Program Files, Games and Windows show at the top, each where it should lead.
    let top = layout::shown(std::path::Path::new("/"));
    say(&format!("the top of the disk shows: {}", top.join(", ")));
    ok &= top == layout::TOP.iter().map(|(n, _)| n.to_string()).collect::<Vec<_>>();
    for (name, real) in layout::TOP {
        let to = std::fs::canonicalize(format!("/{name}")).map(|p| p.display().to_string()).unwrap_or_else(|e| format!("nowhere ({e})"));
        say(&format!("  {name} -> {to}"));
        ok &= to == real;
    }
    let docs = std::path::Path::new("/Users/hearth/Documents");
    say(&format!("  in Users\\hearth: {}", layout::shown(std::path::Path::new("/Users/hearth")).join(", ")));
    ok &= docs.is_dir();
    // AppData: where Linux apps keep their settings is AppData\Roaming.
    let roaming = std::fs::canonicalize("/Users/hearth/.config").map(|p| p.display().to_string()).unwrap_or_default();
    say(&format!("  Users\\hearth\\AppData\\Roaming is where apps keep settings ({roaming})"));
    ok &= roaming.ends_with("/hearth/AppData/Roaming");
    let pd = std::fs::canonicalize("/ProgramData").map(|p| p.display().to_string()).unwrap_or_default();
    say(&format!("  ProgramData (hidden) -> {pd}"));
    ok &= pd == "/var/lib";
    // Kept across starts (and updates): a count in your Documents, on the data partition.
    if let layout::Kept::Disk(_) = kept {
        let f = docs.join(".hearth-starts");
        let n = read(&f.to_string_lossy()).parse::<u32>().unwrap_or(0) + 1;
        ok &= std::fs::write(&f, n.to_string()).is_ok();
        unsafe { libc::sync() };
        say(&format!("FILES-KEPT: your files have seen {n} start(s) on this disk"));
    }
    // The terminal speaks C:\: Hearth's Windows commands in the shell (brush), with hearth-win for the paths.
    if !["/bin/python3", "/usr/bin/python3"].iter().any(|p| std::path::Path::new(p).exists()) {
        // Hearth's Windows commands are Python's since 1.18: with it in the system this is a check like the others.
        say("NOT CHECKED: the terminal's C:\\ commands (they need Python, which isn't in this system yet)");
    } else if std::path::Path::new("/bin/hearth-win").exists() {
        let script = r#". /usr/share/hearth/shell/windows-commands.bash
cd 'C:\Users\hearth\Documents' && pwd
md 'C:\Users\hearth\Documents\From the terminal'
cd 'c:\users\HEARTH\documents\From the terminal' && echo made > note.txt
type 'C:\Users\hearth\Documents\From the terminal\note.txt'
hearth-win show /home/hearth/.config
hearth-win expand '%APPDATA%\Hearth'
hearth-win real '%USERPROFILE%\Pictures'
dir 'C:\Users\hearth' | wc -l"#;
        say("$ (the terminal speaks C:\\) cd C:\\Users\\hearth\\Documents; md; type; hearth-win show / expand / real; dir");
        match Command::new("/bin/sh").args(["-c", script]).env("PS1", "C:\\> ").env("HOME", "/home/hearth").env("USER", "hearth").output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).to_string();
                for l in text.lines() {
                    say(&format!("  {l}"));
                }
                for l in String::from_utf8_lossy(&out.stderr).lines().take(6) {
                    say(&format!("  ! {l}"));
                }
                let want = ["/Users/hearth/Documents", "made", "C:\\Users\\hearth\\AppData\\Roaming", "C:\\Users\\hearth\\AppData\\Roaming\\Hearth", "/Users/hearth/Pictures"];
                let good = want.iter().all(|w| text.lines().any(|l| l.trim() == *w));
                say(if good { "TERMINAL-C: the terminal speaks C:\\" } else { "the terminal's C:\\ answers weren't right" });
                ok &= good;
            }
            Err(e) => {
                say(&format!("couldn't run the shell: {e}"));
                ok = false;
            }
        }
    }
    // Drive letters: a disk plugged in is opened as D: (or the letter it had before).
    if read("/proc/cmdline").contains("hearth.test.drive=1") {
        let mut list = String::new();
        for _ in 0..50 {
            list = read("/run/hearth/drives.json");
            if list.contains("\"letter\"") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let hello = read("/run/media/hearth/D/hello.txt");
        say(&format!("DRIVE-D: {} (D:\\hello.txt says {hello:?})", if list.contains("\"letter\": \"D\"") { "the stick is D:" } else { "no D:" }));
        say(&format!("  remembered in AppData\\Roaming\\hearth\\drive-letters.json: {}", read("/home/hearth/.config/hearth/drive-letters.json").replace('\n', " ")));
        for l in list.lines().filter(|l| l.contains("letter")) {
            say(&format!("  {}", l.trim()));
        }
        for l in read("/run/log/drives.log").lines() {
            say(&format!("  {l}"));
        }
        ok &= hello == "Hello from a USB stick";
    }
    // The screen: the start-up picture, drawn by hearth-splash straight onto the graphics card.
    if std::path::Path::new("/dev/dri/card0").exists() {
        let kernel = read("/proc/sys/kernel/osrelease");
        say("$ hearth-splash (the screen)");
        match Command::new("/bin/hearth-splash").args(["8", "FROM SCRATCH - BUILT FROM SOURCE", &format!("LINUX {kernel} - HEARTH-INIT - RUST")]).status() {
            Ok(s) if s.success() => say("the start-up picture was on the screen"),
            Ok(s) => say(&format!("hearth-splash stopped: {s}")),
            Err(e) => say(&format!("couldn't run hearth-splash: {e}")),
        }
    } else {
        say("no graphics card here (/dev/dri/card0): no picture");
    }
    // The C groundwork: libinput finds the keyboard and mouse, xkbcommon types a letter.
    if std::path::Path::new("/bin/hearth-inputcheck").exists() {
        say("$ hearth-inputcheck");
        ok &= run("/bin/hearth-inputcheck", &[]);
    }
    // The desktop's groundwork: Firehold (Hearth's compositor, Rust) on the graphics card, showing the first window.
    // Only on a graphics card's own driver: the firmware's screen (simpledrm, there on every PC that starts with
    // UEFI) shows the start-up picture, but Firehold doesn't draw on it yet.
    let cards = graphics::cards();
    let (card, card_driver) = graphics::pick(&cards).cloned().unwrap_or_default();
    if std::path::Path::new("/bin/firehold-comp").exists() && !card.is_empty() {
        // (Nor on a virtual PC's plain card, bochs, which has no part Firehold can draw with.)
        if graphics::firmware_screen(&card_driver) || card_driver.starts_with("bochs") {
            say(&format!("the screen is the firmware's ({card_driver}): Firehold waits for a graphics card's own driver"));
        } else {
            let draw = graphics::draw_with(&card_driver);
            say(&format!("the screen is {card} (driver: {card_driver}), drawing {}", draw.words));
            ok &= firehold(&draw);
        }
    }
    // Sound and the message bus (what other people's apps stand on): started as you, then asked if they answer.
    // Said, not yet a reason to fail the start: this is their first time in a real system.
    if std::path::Path::new("/bin/pipewire").exists() {
        use std::os::unix::process::CommandExt;
        let runtime = "/run/user/1000";
        graphics::prepare(runtime);
        let (mut helpers, said) = graphics::session_helpers(runtime);
        for l in said {
            say(&format!("session: {l}"));
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
        let ask = |program: &str, args: &[&str]| -> String {
            match Command::new(program).args(args).uid(1000).gid(1000).env("XDG_RUNTIME_DIR", runtime).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={runtime}/bus")).env("HOME", "/home/hearth").output() {
                Ok(o) if o.status.success() => format!("answers ({} lines)", String::from_utf8_lossy(&o.stdout).lines().count()),
                Ok(o) => format!("doesn't answer ({}): {}", o.status, String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("")),
                Err(e) => format!("couldn't be asked: {e}"),
            }
        };
        say(&format!("SOUND: PipeWire {}", ask("/bin/pw-cli", &["info", "0"])));
        say(&format!("SOUND: WirePlumber {}", ask("/bin/wpctl", &["status"])));
        say(&format!("BUS: the session's message bus {}", ask("/bin/dbus-send", &["--session", "--dest=org.freedesktop.DBus", "--print-reply", "/org/freedesktop/DBus", "org.freedesktop.DBus.ListNames"])));
        say(&format!("FONTS: Fontconfig {}", ask("/bin/fc-list", &[])));
        for name in ["dbus-daemon", "pipewire", "wireplumber"] {
            let text = read(&format!("/run/log/{name}.log"));
            for l in text.lines().take(6) {
                say(&format!("  {name}: {l}"));
            }
        }
        for k in helpers.iter_mut() {
            let _ = k.kill();
            let _ = k.wait();
        }
    }
    // The logs.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let beats = read("/run/log/heartbeat.log");
    say(&format!("the heartbeat's log has {} lines; hearth-init's has {}", beats.lines().count(), read("/run/log/hearth-init.log").lines().count()));
    ok &= !beats.is_empty();
    // Writing and reading a file in memory.
    ok &= std::fs::write("/tmp/hello", "hearth").is_ok() && read("/tmp/hello") == "hearth";
    // The shell (brush, Rust): sums, loops, pipes.
    say("$ sh -c 'echo $((6 * 7)); for i in 1 2 3; do echo -n $i; done; echo; echo hearth | tr a-z A-Z'");
    match Command::new("/bin/sh").args(["-c", "echo $((6 * 7)); for i in 1 2 3; do echo -n $i; done; echo; echo hearth | tr a-z A-Z"]).output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            for l in text.lines() {
                say(&format!("  {l}"));
            }
            let good = text.lines().collect::<Vec<_>>() == ["42", "123", "HEARTH"];
            if !good {
                say(&format!("  the shell said something else: {:?} {}", text, String::from_utf8_lossy(&out.stderr)));
            }
            ok &= good;
        }
        Err(e) => {
            say(&format!("couldn't run the shell: {e}"));
            ok = false;
        }
    }
    // Users.
    say("$ id; whoami");
    ok &= run("/bin/id", &[]);
    ok &= run("/bin/whoami", &[]);
    // The service manager: the heartbeat service writes the time every second; stopped, it's started again.
    for _ in 0..30 {
        manager.tick();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // (Empty for a moment each second, while it's being written: looked at again.)
    let beat = (0..20).map(|_| read("/run/heartbeat")).find(|b| !b.is_empty() || { std::thread::sleep(std::time::Duration::from_millis(100)); false }).unwrap_or_default();
    say(&format!("heartbeat service wrote: {beat}"));
    ok &= !beat.is_empty();
    if let Some(pid) = manager.pid("heartbeat") {
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        for _ in 0..30 {
            manager.tick();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let again = manager.pid("heartbeat");
        say(&format!("stopped the heartbeat (process {pid}); it's running again as {again:?}"));
        ok &= again.is_some_and(|p| p != pid);
    } else {
        say("the heartbeat service isn't running");
        ok = false;
    }
    for l in manager.log.drain(..) {
        say(&format!("services: {l}"));
    }
    // The network: the kernel set it up (ip=dhcp); fetch a page from the internet.
    say("network:");
    for l in read("/proc/net/route").lines().take(3) {
        say(&format!("  {l}"));
    }
    match fetch("example.com", 80) {
        Ok(first) => say(&format!("  http://example.com answered: {first}")),
        Err(e) => {
            // The build machines may not let the virtual machine out; say so, but don't fail the boot for it.
            say(&format!("  couldn't reach the internet: {e}"));
        }
    }
    ok
}

/// The first line of a web page's answer (plain HTTP, std only).
/// seatd hands out the screen and input devices; Firehold takes them and starts hearth-hello in a window. Says
/// FIREHOLD-SHOWN once the window has drawn (the build machine takes its picture then), and stops both afterwards.
fn firehold(draw: &graphics::Draw) -> bool {
    use std::process::Stdio;
    // The desktop runs as you (hearth, 1000), as after signing in: seatd hands it the screen and input devices.
    let runtime = "/run/user/1000";
    let _ = std::fs::create_dir_all(runtime);
    graphics::prepare(runtime);
    let mantel = std::path::Path::new("/bin/hearth-mantel").exists();
    let files = std::path::Path::new("/bin/hearth-files-app").exists();
    let autostart = match (mantel, files) {
        // Files comes when Win+E is pressed (the build machine presses it: DESKTOP-READY)
        (true, true) => "/bin/hearth-mantel session & sleep 3; exec /bin/hearth-hello",
        (true, false) => "/bin/hearth-mantel session & sleep 3; exec /bin/hearth-hello",
        _ => "exec /bin/hearth-hello",
    };
    say(&format!("$ seatd; firehold-comp --tty-udev --no-xwayland -- sh -c '{autostart}' (as hearth)"));
    let seatd = Command::new("/bin/seatd").args(["-u", "hearth", "-g", "hearth"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let log = match std::fs::File::create("/run/log/firehold.log") {
        Ok(f) => f,
        Err(e) => {
            say(&format!("couldn't write Firehold's log: {e}"));
            return false;
        }
    };
    let comp = graphics::desktop(draw, autostart, runtime)
        .stdout(log.try_clone().map(Stdio::from).unwrap_or(Stdio::null()))
        .stderr(Stdio::from(log))
        .spawn();
    let mut comp = match comp {
        Ok(c) => c,
        Err(e) => {
            say(&format!("couldn't start Firehold: {e}"));
            return false;
        }
    };
    let mut shown = false;
    for _ in 0..300 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if read("/run/log/firehold.log").contains("HELLO-SHOWN") {
            shown = true;
            break;
        }
        if let Ok(Some(_)) = comp.try_wait() {
            break;
        }
    }
    if shown {
        if mantel {
            // Mantel draws its wallpaper, bar and dock as the window comes up (on the CPU: give it time).
            std::thread::sleep(std::time::Duration::from_secs(10));
        }
        if files {
            // The build machine presses Win+E now: Files should open on This PC.
            say("DESKTOP-READY: press Win+E");
            std::thread::sleep(std::time::Duration::from_secs(25));
        }
        say(if mantel { "FIREHOLD-SHOWN: Firehold is on the screen with Mantel and hearth-hello's window" } else { "FIREHOLD-SHOWN: Firehold is on the screen with hearth-hello's window" });
        std::thread::sleep(std::time::Duration::from_secs(6));
    } else {
        say("Firehold didn't show the window; its log:");
    }
    let text = read("/run/log/firehold.log");
    let lines: Vec<&str> = text.lines().collect();
    for l in lines.iter().skip(lines.len().saturating_sub(if shown { 20 } else { 40 })) {
        say(&format!("  {l}"));
    }
    // Mantel's own lines (everything that isn't Firehold's or Smithay's), and the wallpaper it made.
    if mantel {
        match std::fs::read_dir("/home/hearth/.cache/hearth") {
            Ok(rd) => {
                for e in rd.flatten() {
                    let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                    say(&format!("  mantel: made {} ({len} bytes)", e.file_name().to_string_lossy()));
                }
            }
            Err(e) => say(&format!("  mantel: no wallpaper made (/root/.cache/hearth: {e})")),
        }
        for l in lines.iter().filter(|l| !l.contains("firehold_comp") && !l.contains("smithay")).take(25) {
            say(&format!("  mantel: {l}"));
        }
    }
    let _ = comp.kill();
    let _ = comp.wait();
    if let Ok(mut s) = seatd {
        let _ = s.kill();
        let _ = s.wait();
    }
    shown
}

fn fetch(host: &str, port: u16) -> Result<String, String> {
    use std::io::Read;
    use std::net::ToSocketAddrs;
    let addr = (host, port).to_socket_addrs().map_err(|e| format!("can't look up {host}: {e}"))?.next().ok_or("no address")?;
    let mut s = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).map_err(|e| e.to_string())?;
    s.write_all(format!("HEAD / HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 256];
    let n = s.read(&mut buf).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string())
}

/// The console: the shell (brush), started again whenever it's closed. Services keep running alongside.
fn console(manager: &mut services::Manager) -> ! {
    say("starting the shell on the console (exit closes it; a new one starts)");
    loop {
        let mut shell = match Command::new("/bin/sh").arg("-l").spawn() {
            Ok(c) => c,
            Err(e) => {
                say(&format!("couldn't start the shell ({e}); the simple prompt instead"));
                prompt();
            }
        };
        loop {
            watchdog::beat();
            manager.tick();
            for l in manager.log.drain(..) {
                say(&format!("services: {l}"));
            }
            watch(manager_pids(manager).chain(std::iter::once(shell.id())));
            reap();
            if let Ok(Some(_)) = shell.try_wait() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
}

fn manager_pids(m: &services::Manager) -> impl Iterator<Item = u32> + '_ {
    m.names().filter_map(|n| m.pid(n))
}

fn prompt() -> ! {
    say("type a command (help for a few to try)");
    let stdin = std::io::stdin();
    loop {
        reap();
        print!("hearth# ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            ["help"] => say("ls, cat, uname -a, df -h, free, poweroff"),
            ["poweroff"] | ["exit"] => power_off(),
            [cmd, rest @ ..] => {
                let path = if cmd.starts_with('/') { cmd.to_string() } else { format!("/bin/{cmd}") };
                match Command::new(&path).args(rest).status() {
                    Ok(_) => {}
                    Err(e) => say(&format!("{cmd}: {e}")),
                }
            }
        }
    }
}

/// The parts' own checks (os-bases/scratch/checks.d, in the system at /usr/share/hearth/checks.d), one after the other,
/// for the build machines (hearth.test.parts=1). Each says what it found and ends with 0 when it's right.
fn part_checks(cmdline: &str) -> bool {
    if !cmdline.split_whitespace().any(|w| w == "hearth.test.parts=1") {
        return true;
    }
    let mut list: Vec<_> = std::fs::read_dir("/usr/share/hearth/checks.d").map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    list.sort();
    let mut all = true;
    for path in list {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let out = Command::new("/bin/sh").arg(&path).stdin(std::process::Stdio::null()).output();
        let (ok, text) = match out {
            Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
            Err(e) => (false, e.to_string()),
        };
        for l in text.lines().take(80) {
            say(&format!("  {name}: {l}"));
        }
        say(&format!("CHECK-{} {name}", if ok { "OK" } else { "FAIL" }));
        all &= ok;
    }
    all
}

fn main() {
    if std::process::id() != 1 {
        say("not started by the kernel (I'm not PID 1): running the checks only");
    }
    mount("proc", "/proc", "proc", 0);
    mount("sysfs", "/sys", "sysfs", 0);
    mount("devtmpfs", "/dev", "devtmpfs", 0);
    // (a hearth-init started again from the updated system has these already)
    if !early::second() {
        mount("tmpfs", "/run", "tmpfs", 0);
        mount("tmpfs", "/tmp", "tmpfs", 0);
    }
    let _ = std::fs::create_dir_all("/run/log");
    let name = CString::new("hearth").unwrap();
    unsafe {
        libc::sethostname(name.as_ptr(), 6);
    }
    std::env::set_var("PATH", "/bin");
    std::env::set_var("HOME", "/root");
    files::mark("hearth-init starts");
    say("Hearth (from scratch) is up");
    let _ = std::fs::create_dir_all("/run/hearth");
    // The start-up picture, until the desktop takes the screen over (hearth-splash until).
    if !early::second() && !read("/proc/cmdline").contains("hearth.test=1") {
        let _ = Command::new("/bin/hearth-splash").arg("until").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
    // The data partition, and this start's updates from the Hearth Store on top (hearth-init starts again from there).
    early::begin(&say);
    crash::follow_kernel();
    // The drivers (the updated system's, when there is one) load beside everything else: what's needed until the desktop is built in.
    let loading = std::thread::spawn(drivers);
    let (list, problems) = services::load(std::path::Path::new("/etc/hearth/services"));
    for p in problems {
        say(&format!("services: {p}"));
    }
    let mut manager = services::Manager::new(list);
    // Your files: Users, Program Files and Games on the data partition (layout.rs).
    let (kept, said) = layout::setup(slots::partition_named("HEARTH-DATA"), &|s, t, k, f| mount(s, t, k, f));
    for l in said {
        say(&l);
    }
    say(&match &kept {
        layout::Kept::Disk(dev) => format!("your files are on the data partition ({dev})"),
        layout::Kept::Memory => "no data partition (a start-up image): your files are kept in memory until restart".into(),
    });
    for l in crash::setup(matches!(kept, layout::Kept::Disk(_)), &|s, t, k, f| mount(s, t, k, f)) {
        say(&l);
    }
    for l in state::kernel_folders().into_iter().chain(state::setup()) {
        say(&l);
    }
    watchdog::start(say);
    files::mark("your files are there");
    // The services start once your files and ProgramData are in place (hearth-drives keeps its letters there).
    manager.start_all();
    // Test mode: HEARTH_TEST=1 on the kernel's command line (the kernel hands it over as a setting), --test, or
    // hearth.test=1 in /proc/cmdline.
    let cmdline = read("/proc/cmdline");
    let test = std::env::var("HEARTH_TEST").is_ok_and(|v| v == "1")
        || std::env::args().any(|a| a == "--test")
        || cmdline.split_whitespace().any(|w| w == "hearth.test=1");
    check_slot(test);
    // The build machines' crash tests, each once on a disk: the kernel crashes, or hearth-init stops answering.
    let once = |what: &str| {
        let done = format!("/data/system/test-{what}");
        cmdline.split_whitespace().any(|w| w == format!("hearth.test.{what}=1")) && !std::path::Path::new(&done).exists() && std::fs::write(&done, "").is_ok()
    };
    if once("crash") {
        say("a test: the kernel crashes now");
        std::thread::sleep(std::time::Duration::from_secs(6));
        let _ = std::fs::write("/proc/sysrq-trigger", "c");
    }
    if once("hang") {
        say("a test: hearth-init stops answering now");
        std::thread::sleep(std::time::Duration::from_secs(600));
    }
    if test {
        let _ = loading.join();
        // The checks take longer than the watchdog waits.
        std::thread::spawn(|| loop {
            watchdog::beat();
            std::thread::sleep(std::time::Duration::from_secs(10));
        });
        let update = cmdline.split_whitespace().find_map(|w| w.strip_prefix("hearth.test.update=")).map(str::to_string);
        if let Some(dev) = update {
            if checks(&mut manager, &kept) && test_update(&dev) {
                say("HEARTH-UPDATE-APPLIED");
                restart();
            }
            say("HEARTH-BOOT-FAILED");
            power_off();
        }
        // A test's own steps, on a second disk (tests.d): run.sh ends with 0 (right), 10 (restart, then go on) or wrong.
        if let Some(dev) = cmdline.split_whitespace().find_map(|w| w.strip_prefix("hearth.test.run=")) {
            mount(dev, "/run/test", "ext4", libc::MS_RDONLY);
            match Command::new("/bin/sh").arg("/run/test/run.sh").status().ok().and_then(|s| s.code()) {
                Some(0) => say("HEARTH-BOOT-OK"),
                Some(10) => restart(),
                c => say(&format!("HEARTH-BOOT-FAILED (the test's steps ended with {c:?})")),
            }
            power_off();
        }
        // hearth.test.only=1: the parts' checks without the base's (a test of one part, in a PC of its own).
        let ok = cmdline.split_whitespace().any(|w| w == "hearth.test.only=1") || checks(&mut manager, &kept);
        if ok & part_checks(&cmdline) {
            say("HEARTH-BOOT-OK");
        } else {
            say("HEARTH-BOOT-FAILED");
        }
        power_off();
    }
    console(&mut manager);
}
