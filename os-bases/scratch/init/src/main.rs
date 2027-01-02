//! hearth-init: the first program the kernel starts (PID 1) in the from-scratch Hearth base, on the Linux kernel.
//!
//! It mounts the system folders, names the computer, says it's up, then either runs the start-up checks and turns
//! the machine off (`hearth.test=1` on the kernel's command line, for the build machines) or gives a simple prompt.
//! It reaps finished programs, as PID 1 must. If anything it needs is missing it says what and keeps going: PID 1
//! must never exit, or the kernel stops.

use hearth_init::{control, crash, early, files, gpu, graphics, graphics_memory, layout, modules, services, slots, state, watchdog};

use std::ffi::CString;
use std::io::Write;
use std::process::Command;

fn say(text: &str) {
    say_as(hearth_log::level_of(text), "init", text)
}

fn say_as(level: hearth_log::Level, part: &str, text: &str) {
    // The console (the kernel gives PID 1 the console as stdout), the log, and init's own small one, which the tests and Recovery read.
    hearth_log::say(part, level, text.strip_prefix("services: ").unwrap_or(text));
    println!("[hearth-init] {text}");
    let _ = std::io::stdout().flush();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/hearth-init.log") {
        let _ = writeln!(f, "{text}");
    }
}

/// What the service manager says, with how serious it is.
fn services_say(manager: &mut services::Manager) {
    for l in manager.log.drain(..) {
        say_as(services::how_serious(&l), "services", &format!("services: {l}"));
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
    // From the USB stick a power mode picked in this session goes back to what it was: some firmware keeps it.
    if hearth_init::keep::from_stick() {
        for e in hearth_init::keep::put_power_back(std::path::Path::new(hearth_init::keep::POWER_BEFORE)) {
            say(&format!("the power mode couldn't be put back: {e}"));
        }
    }
    watchdog::stopping();
    crash::mark_clean();
    // The log's keeper has ended too: the last lines are put in from here.
    hearth_log::keep::last_words(std::path::Path::new(hearth_log::BASE), std::path::Path::new(hearth_log::RUN));
    state::unmount_all();
}

fn restart() -> ! {
    go_down(control::Power::Restart)
}

/// The last of it: everything written and closed, then the power (or the restart).
fn go_down(how: control::Power) -> ! {
    say(match how {
        control::Power::Restart => "restarting",
        _ => "turning off",
    });
    last_things();
    unsafe {
        libc::sync();
        libc::reboot(match how {
            control::Power::Restart => libc::RB_AUTOBOOT,
            control::Power::Off => libc::RB_POWER_OFF,
            control::Power::Halt => libc::RB_HALT_SYSTEM,
        });
    }
    // reboot() only returns if it failed; PID 1 must not exit.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

/// Turning off or restarting, as asked (logind asks for it when Mantel's power menu does): your session and the
/// services stop in order, then whatever is left is ended, then the disks are closed.
fn shut_down(manager: &mut services::Manager, how: control::Power) -> ! {
    if std::process::id() != 1 {
        std::process::exit(0); // run by hand on another system: that one isn't ours to turn off
    }
    say(if how == control::Power::Restart { "restarting: stopping what's running" } else { "turning off: stopping what's running" });
    let _ = std::fs::write("/run/hearth/stopping", "");
    watchdog::stopping();
    manager.stop_all(std::time::Duration::from_secs(20));
    services_say(manager);
    for (sig, wait) in [(libc::SIGTERM, 5000), (libc::SIGKILL, 1000)] {
        unsafe { libc::kill(-1, sig) };
        let begun = std::time::Instant::now();
        while begun.elapsed().as_millis() < wait {
            // everything left is PID 1's now: none left means done
            if unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) } < 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    go_down(how)
}

/// The build machines' update test: the new system on a second disk (hearth.test.update=/dev/vdb).
fn test_update(dev: &str) -> bool {
    mount(dev, "/run/update", "ext4", libc::MS_RDONLY);
    say(&format!("$ hearth-update apply (from {dev})"));
    let ok = run("/bin/hearth-update", &["apply", "/run/update/system.sqfs", "/run/update/linux.efi"]);
    ok && run("/bin/hearth-update", &["status"])
}

fn power_off() -> ! {
    go_down(control::Power::Off)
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
    let Some(mut ix) = modules::Index::load() else {
        say("drivers: this kernel has none to load (all built in)");
        return;
    };
    graphics_memory::hand_over(&mut ix, &say);
    let t = std::time::Instant::now();
    let r = modules::coldplug(&ix);
    // What's in this PC, for Send logs and devices/parts.
    let _ = std::fs::write("/run/log/parts.txt", modules::modaliases(std::path::Path::new("/sys/devices")).join("\n") + "\n");
    say(&format!("drivers: loaded {} in {} ms{}", r.loaded.len(), t.elapsed().as_millis(), if r.loaded.is_empty() { String::new() } else { format!(": {}", r.loaded.join(", ")) }));
    for p in &r.problems {
        say(&format!("drivers: couldn't load {p}"));
    }
    gpu::after_drivers(&ix, &say);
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
    // The terminal speaks C:\: Hearth's Windows commands in the shell (bash), with hearth-win for the paths.
    if !["/bin/python3", "/usr/bin/python3"].iter().any(|p| std::path::Path::new(p).exists()) {
        // Hearth's Windows commands are Python's since 1.18: with it in the system this is a check like the others.
        say("NOT CHECKED: the terminal's C:\\ commands (they need Python, which isn't in this system yet)");
    } else if std::path::Path::new("/bin/hearth-win").exists() {
        let script = r#"PS1='C:\> '
. /usr/share/hearth/shell/windows-commands.bash
cd 'C:\Users\hearth\Documents' && pwd
md 'C:\Users\hearth\Documents\From the terminal'
cd 'c:\users\HEARTH\documents\From the terminal' && echo made > note.txt
type 'C:\Users\hearth\Documents\From the terminal\note.txt'
hearth-win show /home/hearth/.config
hearth-win expand '%APPDATA%\Hearth'
hearth-win real '%USERPROFILE%\Pictures'
dir 'C:\Users\hearth' | wc -l"#;
        say("$ (the terminal speaks C:\\) cd C:\\Users\\hearth\\Documents; md; type; hearth-win show / expand / real; dir");
        match Command::new("/bin/bash").args(["-c", script]).env("HOME", "/home/hearth").env("USER", "hearth").output() {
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
    // The shell: sums, loops, pipes.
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

/// One round of PID 1's work: the services, whoever asks for something, finished programs.
fn round(manager: &mut services::Manager, server: Option<&control::Server>, own: Option<u32>) {
    watchdog::beat();
    if let Some(how) = server.and_then(|s| s.answer(manager)) {
        shut_down(manager, how);
    }
    manager.tick();
    services_say(manager);
    watch(manager.pids().into_iter().chain(own));
    reap();
}

/// PID 1's work from here on. The PC's own screen is the login screen's and the desktop's (hearth-login). There's no
/// open root prompt on a PC, unless it can't sign anyone in at all; the build machines ask for one on a line of their
/// own (hearth.test.shell=ttyS1), and `hearth.shell=1` puts one on the console.
fn keep_going(manager: &mut services::Manager, server: Option<control::Server>, cmdline: &str) -> ! {
    let waiter = control::Waiter::new();
    let line = cmdline.split_whitespace().find_map(|w| w.strip_prefix("hearth.test.shell=")).map(|t| format!("/dev/{t}"));
    let console = cmdline.split_whitespace().any(|w| w == "hearth.shell=1") || !std::path::Path::new("/usr/bin/greetd").exists();
    let start = || -> Option<std::process::Child> {
        let mut c = Command::new("/bin/sh");
        if let Some(l) = &line {
            let f = std::fs::OpenOptions::new().read(true).write(true).open(l).ok()?;
            c.stdin(f.try_clone().ok()?).stdout(f.try_clone().ok()?).stderr(f);
        } else if console {
            c.arg("-l");
        } else {
            return None;
        }
        c.spawn().map_err(|e| say(&format!("couldn't start the shell: {e}"))).ok()
    };
    if console {
        say("starting the shell on the console (exit closes it; a new one starts)");
    }
    let mut shell = start();
    loop {
        round(manager, server.as_ref(), shell.as_ref().map(|s| s.id()));
        if shell.as_mut().is_some_and(|s| !matches!(s.try_wait(), Ok(None))) {
            std::thread::sleep(std::time::Duration::from_millis(300));
            shell = start();
        }
        waiter.wait(server.as_ref(), control::nap(manager));
    }
}

/// The parts' own checks (os-bases/scratch/checks.d, in the system at /usr/share/hearth/checks.d), one after the other,
/// for the build machines (hearth.test.parts=1). Each says what it found and ends with 0 when it's right.
fn part_checks(cmdline: &str, manager: &mut services::Manager, server: Option<&control::Server>) -> bool {
    if !cmdline.split_whitespace().any(|w| w == "hearth.test.parts=1") {
        return true;
    }
    let mut list: Vec<_> = std::fs::read_dir("/usr/share/hearth/checks.d").map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
    list.sort();
    let mut all = true;
    for path in list {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        // PID 1's own work goes on while a check runs (it may ask for services), and one that hangs is ended.
        let file = format!("/run/hearth/check-{name}.out");
        let run = std::fs::File::create(&file).and_then(|f| Ok((f.try_clone()?, f))).and_then(|(a, b)| Command::new("/bin/sh").arg(&path).stdin(std::process::Stdio::null()).stdout(a).stderr(b).spawn());
        let (ok, text) = match run {
            Ok(mut c) => {
                let begun = std::time::Instant::now();
                let ok = loop {
                    round(manager, server, Some(c.id()));
                    match c.try_wait() {
                        Ok(Some(s)) => break s.success(),
                        Ok(None) if begun.elapsed().as_secs() < 300 => {}
                        _ => {
                            let _ = c.kill();
                            let _ = c.wait();
                            say(&format!("  {name}: ended: it took longer than five minutes"));
                            break false;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                };
                (ok, String::from_utf8_lossy(&std::fs::read(&file).unwrap_or_default()).into_owned())
            }
            Err(e) => (false, e.to_string()),
        };
        for l in text.lines().take(300) {
            say(&format!("  {name}: {l}"));
        }
        say(&format!("CHECK-{} {name}", if ok { "OK" } else { "FAIL" }));
        all &= ok;
    }
    all
}

fn main() {
    // Games and Proton open many files at once: every program may raise its own limit to 524288, as on other Linux
    // systems (the kernel's 4096 isn't enough); what a program starts with stays 1024.
    unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &libc::rlimit { rlim_cur: 1024, rlim_max: 524288 }) };
    if std::process::id() != 1 {
        say("not started by the kernel (I'm not PID 1): running the checks only");
    } else {
        // This one's own memory is never put away on a drive: when that drive stops answering, the kernel would stop with it.
        // (MCL_ONFAULT, 4: what it uses, as it uses it)
        unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE | 4) };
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
    hearth_log::keep::prepare();
    let name = CString::new("brackhorn").unwrap();
    unsafe {
        libc::sethostname(name.as_ptr(), name.as_bytes().len() as _);
    }
    std::env::set_var("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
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
    // Ctrl+Alt+Del on a text screen doesn't cut the power off under everything.
    unsafe { libc::reboot(libc::RB_DISABLE_CAD) };
    let (list, problems) = services::load(std::path::Path::new("/etc/hearth/services"));
    for p in problems {
        say(&format!("services: {p}"));
    }
    // The heartbeat only shows the build machines that services are started and started again: no PC needs it every second.
    let testing = read("/proc/cmdline").split_whitespace().any(|w| w == "hearth.test=1");
    let mut manager = services::Manager::new(list.into_iter().filter(|s| testing || s.name != "heartbeat").collect());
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
    let server = control::Server::new(&control::system_socket(), true).map_err(|e| say(&format!("nobody can ask for services: {e}"))).ok();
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
            // hearth.test.live=1: beside everything else, as on somebody's PC: the services go on (they stand still otherwise).
            if cmdline.split_whitespace().any(|w| w == "hearth.test.live=1") {
                std::thread::spawn(|| {
                    // (its end is written down: PID 1 collects every child that ends, so there may be nothing left to ask)
                    let _ = Command::new("/bin/sh").args(["-c", "/bin/sh /run/test/run.sh; echo $? > /run/test-ended.new; mv /run/test-ended.new /run/test-ended"]).spawn();
                    let code = loop {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        if let Ok(t) = std::fs::read_to_string("/run/test-ended") {
                            break t.trim().to_string();
                        }
                    };
                    match code.as_str() {
                        "0" => say("HEARTH-BOOT-OK"),
                        "10" => restart(),
                        c => say(&format!("HEARTH-BOOT-FAILED (the test's steps ended with {c})")),
                    }
                    power_off();
                });
                return keep_going(&mut manager, server, &cmdline);
            }
            match Command::new("/bin/sh").arg("/run/test/run.sh").status().ok().and_then(|s| s.code()) {
                Some(0) => say("HEARTH-BOOT-OK"),
                Some(10) => restart(),
                c => say(&format!("HEARTH-BOOT-FAILED (the test's steps ended with {c:?})")),
            }
            power_off();
        }
        // hearth.test.only=1: the parts' checks without the base's (a test of one part, in a PC of its own).
        let ok = cmdline.split_whitespace().any(|w| w == "hearth.test.only=1") || checks(&mut manager, &kept);
        if ok & part_checks(&cmdline, &mut manager, server.as_ref()) {
            say("HEARTH-BOOT-OK");
        } else {
            say("HEARTH-BOOT-FAILED");
        }
        power_off();
    }
    keep_going(&mut manager, server, &cmdline);
}
