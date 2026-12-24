//! hearth-devicecheck: the build machine's check of everything about parts, inside a started Hearth (checks.d/60-devices.sh).
//! It makes pretend input devices, asks udev and the kernel what they think, and with hearth.test.sleep=1 on the start
//! line sleeps and wakes. Every line says what was looked at; ends with 1 when one was wrong.

use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

struct Check {
    bad: Vec<String>,
    right: Vec<String>,
}

impl Check {
    fn is(&mut self, ok: bool, what: &str) {
        if ok {
            self.right.push(what.to_string());
        } else {
            self.bad.push(what.to_string());
        }
    }
}

fn read(p: impl AsRef<Path>) -> String {
    fs::read(p).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
}

fn list(p: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn out(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(o) => format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("{program}: {e}"),
    }
}

fn until(secs: u64, f: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while !f() {
        if t.elapsed().as_secs() >= secs {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

fn group(name: &str) -> Option<u32> {
    read("/etc/group").lines().find(|l| l.starts_with(&format!("{name}:")))?.split(':').nth(2)?.parse().ok()
}

/// A pretend input device, there for as long as this is kept.
struct Pretend {
    _f: fs::File,
    event: String,
}

struct Kind<'a> {
    name: &'a str,
    bus: u16,
    ids: (u16, u16),
    keys: Vec<u16>,
    rel: &'a [u16],
    /// (axis, from, to, per mm)
    abs: &'a [(u16, i32, i32, i32)],
    props: &'a [u16],
    /// what udev should call it
    tag: &'a str,
}

fn pretend(k: &Kind) -> std::io::Result<Pretend> {
    let f = fs::OpenOptions::new().read(true).write(true).open("/dev/uinput")?;
    let fd = f.as_raw_fd();
    let set = |what: u64, v: u16| -> std::io::Result<()> {
        if unsafe { libc::ioctl(fd, what as _, v as libc::c_int) } < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    };
    const EV: u64 = 0x4004_5564;
    if !k.keys.is_empty() {
        set(EV, 1)?;
        for c in &k.keys {
            set(EV + 1, *c)?;
        }
    }
    if !k.rel.is_empty() {
        set(EV, 2)?;
        for c in k.rel {
            set(EV + 2, *c)?;
        }
    }
    for p in k.props {
        set(0x4004_556E, *p)?;
    }
    if !k.abs.is_empty() {
        set(EV, 3)?;
        for (code, from, to, res) in k.abs {
            set(EV + 3, *code)?;
            // struct uinput_abs_setup: code, padding, then value, minimum, maximum, fuzz, flat, resolution
            let mut b = [0u8; 28];
            b[..2].copy_from_slice(&code.to_ne_bytes());
            for (i, v) in [0, *from, *to, 0, 0, *res].iter().enumerate() {
                b[4 + i * 4..8 + i * 4].copy_from_slice(&v.to_ne_bytes());
            }
            if unsafe { libc::ioctl(fd, 0x401C_5504u64 as _, b.as_ptr()) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    // struct uinput_setup: bus, vendor, product, version, name[80], ff_effects_max
    let mut b = [0u8; 92];
    for (i, v) in [k.bus, k.ids.0, k.ids.1, 1].iter().enumerate() {
        b[i * 2..i * 2 + 2].copy_from_slice(&v.to_ne_bytes());
    }
    b[8..8 + k.name.len()].copy_from_slice(k.name.as_bytes());
    let mut name = [0u8; 64];
    unsafe {
        if libc::ioctl(fd, 0x405C_5503u64 as _, b.as_ptr()) < 0 || libc::ioctl(fd, 0x5501u64 as _) < 0 || libc::ioctl(fd, 0x8040_552Cu64 as _, name.as_mut_ptr()) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    let input = String::from_utf8_lossy(&name).trim_end_matches('\0').to_string();
    let dir = format!("/sys/devices/virtual/input/{input}");
    until(3, || list(&dir).iter().any(|n| n.starts_with("event")));
    let event = list(&dir).into_iter().find(|n| n.starts_with("event")).ok_or(std::io::Error::other("it has no event file"))?;
    Ok(Pretend { _f: f, event })
}

fn input(c: &mut Check) {
    let keys: Vec<u16> = (1..=88).collect();
    let mt = [(0x00, 0, 1200, 12), (0x01, 0, 700, 10), (0x2f, 0, 4, 0), (0x35, 0, 1200, 12), (0x36, 0, 700, 10), (0x39, 0, 65535, 0)];
    let kinds = [
        // the owner's laptop's touchpad, by its numbers
        Kind { name: "SYNA2BA6:00 06CB:CE2D Touchpad", bus: 0x18, ids: (0x06cb, 0xce2d), keys: vec![0x110, 0x145, 0x14a, 0x14d, 0x14e], rel: &[], abs: &mt, props: &[0, 2], tag: "ID_INPUT_TOUCHPAD=1" },
        // the ROG Ally's touchscreen
        Kind { name: "NVTK0603:00 0603:F200", bus: 0x18, ids: (0x0603, 0xf200), keys: vec![0x14a], rel: &[], abs: &mt, props: &[1], tag: "ID_INPUT_TOUCHSCREEN=1" },
        Kind { name: "Hearth test pen tablet", bus: 3, ids: (0x056a, 0x0357), keys: vec![0x140, 0x141, 0x14a, 0x14b, 0x14c], rel: &[], abs: &[(0, 0, 44704, 200), (1, 0, 29600, 200), (0x18, 0, 8191, 0)], props: &[0], tag: "ID_INPUT_TABLET=1" },
        Kind { name: "Hearth test keyboard", bus: 3, ids: (0x046d, 0xc221), keys: keys.clone(), rel: &[], abs: &[], props: &[], tag: "ID_INPUT_KEYBOARD=1" },
        Kind { name: "Hearth test mouse", bus: 3, ids: (0x046d, 0xc077), keys: vec![0x110, 0x111, 0x112], rel: &[0, 1, 8], abs: &[], props: &[], tag: "ID_INPUT_MOUSE=1" },
        Kind {
            name: "Hearth test pad",
            bus: 3,
            ids: (0x045e, 0x028e),
            keys: vec![0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e],
            rel: &[],
            abs: &[(0, -32768, 32767, 0), (1, -32768, 32767, 0), (2, 0, 255, 0), (3, -32768, 32767, 0), (4, -32768, 32767, 0), (5, 0, 255, 0), (16, -1, 1, 0), (17, -1, 1, 0)],
            props: &[],
            tag: "ID_INPUT_JOYSTICK=1",
        },
        Kind { name: "Hearth test gyro", bus: 3, ids: (0x054c, 0x0ce6), keys: vec![], rel: &[], abs: &[(0, -8, 8, 0), (1, -8, 8, 0), (2, -8, 8, 0)], props: &[6], tag: "ID_INPUT_ACCELEROMETER=1" },
        // a keyboard that says it's a pad too, as some for games do
        Kind { name: "Hearth test keyboard and pad", bus: 3, ids: (0x045e, 0x0999), keys: (1..=88).chain([0x130, 0x131, 0x133, 0x134]).collect(), rel: &[], abs: &[(0, -128, 127, 0), (1, -128, 127, 0)], props: &[], tag: "ID_INPUT_KEYBOARD=1" },
        Kind { name: "Hearth test power button", bus: 0x19, ids: (0, 1), keys: vec![116], rel: &[], abs: &[], props: &[], tag: "ID_INPUT_KEY=1" },
    ];
    let mut made = Vec::new();
    for k in &kinds {
        match pretend(k) {
            Ok(p) => made.push((k, p)),
            Err(e) => c.is(false, &format!("a pretend {} could be made: {e}", k.name)),
        }
    }
    out("/bin/udevadm", &["settle", "--timeout=10"]);
    for (k, p) in &made {
        let node = format!("/dev/input/{}", p.event);
        let info = out("/bin/udevadm", &["info", "--query=property", &format!("--name={node}")]);
        let tags: Vec<&str> = info.lines().filter(|l| l.starts_with("ID_INPUT") || l.starts_with("CURRENT_TAGS")).collect();
        c.is(info.lines().any(|l| l == k.tag), &format!("udev knows {} is what it is ({})", k.name, tags.join(" ")));
        // the wrong names would send it to the wrong place in libinput
        for wrong in ["ID_INPUT_TOUCHPAD=1", "ID_INPUT_TABLET=1", "ID_INPUT_TOUCHSCREEN=1", "ID_INPUT_JOYSTICK=1", "ID_INPUT_KEYBOARD=1", "ID_INPUT_MOUSE=1"] {
            if wrong != k.tag && !k.name.ends_with("and pad") && info.lines().any(|l| l == wrong) {
                c.is(false, &format!("{} isn't also {wrong}", k.name));
            }
        }
        let theirs = ["ID_INPUT_JOYSTICK=1", "ID_INPUT_ACCELEROMETER=1"].contains(&k.tag);
        // (TAGS keeps what was ever said about it, CURRENT_TAGS what is now: a keyboard is in neither)
        let said = info.lines().any(|l| (l.starts_with("CURRENT_TAGS=") || (!theirs && l.starts_with("TAGS="))) && l.contains(":uaccess:"));
        c.is(said == theirs, &format!("{} {} whoever is at the PC (uaccess)", k.name, if theirs { "goes to" } else { "doesn't go to" }));
        let m = fs::metadata(&node);
        c.is(m.as_ref().is_ok_and(|m| Some(m.gid()) == group("input") && m.mode() & 0o777 == 0o660), &format!("{node} belongs to the input group"));
    }
    if Path::new("/bin/hearth-inputcheck").exists() {
        let text = out("/bin/hearth-inputcheck", &[]);
        let line = |n: &str| text.lines().find(|l| l.contains(n)).unwrap_or("not found").to_string();
        let pad = line("SYNA2BA6");
        c.is(pad.contains("pointer") && pad.contains("gestures"), &format!("libinput takes the touchpad as a touchpad: {pad}"));
        let touch = line("NVTK0603");
        c.is(touch.contains("(touch"), &format!("libinput takes the touchscreen as one: {touch}"));
        c.is(line("Hearth test pad") == "not found", "libinput leaves pads alone");
    }
}

fn nodes(c: &mut Check) {
    let mut node = |path: &str, grp: Option<&str>, mode: u32| {
        let Ok(m) = fs::metadata(path) else {
            c.is(false, &format!("{path} is there"));
            return;
        };
        let right = grp.is_none_or(|g| Some(m.gid()) == group(g)) && m.mode() & 0o777 == mode;
        c.is(right, &format!("{path}: group {} ({}), {:o}", m.gid(), grp.unwrap_or("any"), m.mode() & 0o777));
    };
    node("/dev/snd/controlC0", Some("audio"), 0o660);
    node("/dev/dri/card0", Some("video"), 0o660);
    node("/dev/uinput", Some("input"), 0o660);
    node("/dev/fuse", None, 0o666);
    node("/dev/net/tun", None, 0o666);
    node("/dev/null", None, 0o666);
    node("/dev/rfkill", None, 0o664);
    // Nothing that can type, or read what's typed, is open to every program, whichever rule (Handheld Daemon's, an app's) would.
    let mut open = Vec::new();
    for (dir, begins) in [("/dev", "hidraw"), ("/dev", "uinput"), ("/dev", "uhid"), ("/dev/input", "event"), ("/dev/input", "js")] {
        for n in list(dir).into_iter().filter(|n| n.starts_with(begins)) {
            // js: reading a pad is fine; writing isn't
            let bits = if begins == "js" { 0o002 } else { 0o006 };
            if fs::metadata(format!("{dir}/{n}")).is_ok_and(|m| m.mode() & bits != 0) {
                open.push(n);
            }
        }
    }
    c.is(open.is_empty(), &format!("keyboards, pads and pretend ones aren't open to every program {open:?}"));
}

fn kernel(c: &mut Check) {
    let cmd = read("/proc/cmdline");
    c.is(read("/proc/sys/kernel/panic").parse::<i32>().is_ok_and(|v| v != 0) || cmd.contains("panic="), "a crashed kernel restarts by itself");
    c.is(read("/sys/kernel/security/lockdown").contains("integrity"), &format!("lockdown is there: {}", read("/sys/kernel/security/lockdown")));
    c.is(read("/sys/kernel/security/lsm").contains("landlock"), &format!("security parts: {}", read("/sys/kernel/security/lsm")));
    c.is(read("/proc/keys").contains("asymmetri") || Path::new("/sys/module/module/parameters/sig_enforce").exists(), "drivers' signatures are looked at");
    let taint = read("/proc/sys/kernel/tainted").parse::<u64>().unwrap_or(u64::MAX);
    c.is(taint & ((1 << 13) | (1 << 7) | (1 << 9)) == 0, &format!("no driver without a signature, no kernel trouble (tainted: {taint})"));
    c.is(Path::new("/proc/config.gz").exists(), "the kernel tells how it was made");
    for m in ["zram", "tun", "wireguard", "nf_tables", "mac80211_hwsim", "hci_vhci", "xpad", "hid_playstation", "ntfs3", "xfs", "cifs", "nfs", "kvm", "snd_sof_pci_intel_tgl", "snd_sof_pci_intel_apl", "snd_soc_sof_da7219", "snd_soc_sof_rt5682", "elants_i2c", "cros_ec_lpcs", "serial_multi_instantiate", "nvidia_wmi_ec_backlight", "amdgpu", "nouveau", "xe"] {
        let there = Path::new("/sys/module").join(m).exists() || out("/sbin/modprobe", &["--check", m]).contains("is here");
        c.is(there, &format!("the driver {m} is in this kernel"));
    }
    let maps = read("/proc/swaps");
    c.is(maps.contains("zram"), "packed memory is on");
}

/// Every part's driver: one without is only wrong when it's a kind a PC can't do without.
fn drivers(c: &mut Check) {
    for d in list("/sys/bus/pci/devices") {
        let p = PathBuf::from("/sys/bus/pci/devices").join(&d);
        let class = read(p.join("class"));
        let driver = fs::read_link(p.join("driver")).ok().and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned()));
        let must = ["0x01", "0x02", "0x03", "0x04", "0x0c03"].iter().any(|k| class.starts_with(k));
        if must || driver.is_some() {
            c.is(driver.is_some(), &format!("{d} {}:{} (class {class}) has a driver: {}", read(p.join("vendor")), read(p.join("device")), driver.unwrap_or("none".into())));
        }
    }
}

fn disks(c: &mut Check) {
    let ids = list("/dev/disk/by-id");
    println!("by-id: {}", ids.join(" "));
    println!("by-label: {}", list("/dev/disk/by-label").join(" "));
    println!("by-path: {}", list("/dev/disk/by-path").join(" "));
    for kind in ["nvme-", "ata-", "usb-"] {
        c.is(ids.iter().any(|n| n.starts_with(kind)), &format!("a disk by its name ({kind}...)"));
    }
    c.is(list("/dev/disk/by-label").iter().any(|n| n == "HEARTHTEST"), "a disk by its label");
    let named = |n: &str| list("/sys/class/net").iter().any(|i| i.starts_with(n));
    c.is(named("en"), &format!("network cards keep their names: {}", list("/sys/class/net").join(" ")));
}

/// Parts and their drivers, disks, sound cards, network cards: the same after a sleep.
fn picture() -> Vec<String> {
    let mut v = Vec::new();
    for d in list("/sys/bus/pci/devices") {
        if let Ok(l) = fs::read_link(format!("/sys/bus/pci/devices/{d}/driver")) {
            v.push(format!("{d}={}", l.file_name().unwrap_or_default().to_string_lossy()));
        }
    }
    for k in ["/sys/class/net", "/sys/class/sound", "/sys/class/drm", "/sys/bus/usb/devices", "/sys/class/input"] {
        v.extend(list(k).into_iter().map(|n| format!("{k}/{n}")));
    }
    v.extend(list("/sys/block").into_iter().filter(|n| !n.starts_with("loop")).map(|n| format!("disk {n}")));
    v
}

fn sleeping(c: &mut Check) {
    let ways = read("/sys/power/mem_sleep");
    println!("this PC can sleep: {ways}");
    for (way, tell) in [("deep", "SLEEP-DEEP"), ("s2idle", "SLEEP-IDLE")] {
        if !ways.contains(way) {
            c.is(false, &format!("this pretend PC can sleep the {way} way"));
            continue;
        }
        let _ = fs::write("/sys/power/mem_sleep", way);
        let _ = fs::write("/sys/power/pm_debug_messages", "1");
        if way == "s2idle" {
            // The keyboard wakes a PC whose own way is s2idle; this pretend one's isn't, so it's told to.
            let _ = fs::write("/sys/devices/platform/i8042/serio0/power/wakeup", "enabled");
        }
        let before = picture();
        // The build machine wakes it, through QEMU's monitor: the first as firmware does, the second by a key. (A
        // pretend PC's clock and power button can't end that one: QEMU doesn't tell the kernel about them then.)
        tell_console(&format!("[hearth-devicecheck] {tell}: sleeping now"));
        let said = out("/bin/hearth-sleep", &["now"]);
        tell_console(&format!("[hearth-devicecheck] {tell}: awake"));
        c.is(said.contains("SLEPT"), &format!("slept and woke ({way}): {}", said.replace('\n', " / ")));
        let same = until(15, || picture() == before);
        let after = picture();
        let gone: Vec<&String> = before.iter().filter(|b| !after.contains(b)).collect();
        c.is(same, &format!("everything is back after it ({way}); gone: {gone:?}"));
        // the disks answer
        for d in list("/sys/block").into_iter().filter(|n| n.starts_with("sd") || n.starts_with("nvme") || n.starts_with("vd")) {
            let ok = Command::new("/bin/dd").args([&format!("if=/dev/{d}"), "of=/dev/null", "bs=4096", "count=1", "iflag=direct"]).output().is_ok_and(|o| o.status.success());
            c.is(ok, &format!("/dev/{d} can be read after it ({way})"));
        }
        c.is(!Path::new("/run/hearth/watchdog-off").exists() && !read("/run/hearth-resumed").is_empty(), "the watchdog is wound again, and when it woke is noted");
    }
}

fn tell_console(text: &str) {
    if let Ok(mut f) = fs::OpenOptions::new().write(true).open("/dev/console") {
        use std::io::Write;
        let _ = writeln!(f, "{text}");
    }
}

/// Who a device's list of rights (its ACL) lets in by name, with what: (account number, rights).
fn named_rights(path: &Path) -> Vec<(u32, u16)> {
    let (Ok(p), name) = (std::ffi::CString::new(path.to_string_lossy().as_bytes()), c"system.posix_acl_access") else { return Vec::new() };
    let mut b = vec![0u8; 4096];
    let n = unsafe { libc::getxattr(p.as_ptr(), name.as_ptr(), b.as_mut_ptr().cast(), b.len()) };
    if n < 4 {
        return Vec::new();
    }
    // a version, then (kind, rights, id) for each; kind 2 is a person by number
    let two = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    (4..n as usize).step_by(8).filter(|i| i + 8 <= n as usize && two(*i) == 2).map(|i| (u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]), two(i + 2))).collect()
}

/// hearth-devicecheck access NUMBER yes|no: whether the devices for whoever is at the PC are that person's now, by name (udev's
/// uaccess and logind), and that a disk and a keyboard never are.
fn access(who: u32, want: bool) -> i32 {
    let mut bad = 0;
    let has = |p: &Path| named_rights(p).iter().any(|(id, r)| *id == who && r & 6 == 6);
    let in_dir = |d: &str, starts: &[&str]| -> Vec<PathBuf> { list(d).iter().filter(|n| starts.iter().any(|s| n.starts_with(s))).map(|n| Path::new(d).join(n)).collect() };
    // The card's drawing side has no screen to look at: it's for the group "render", which people here are in, and nobody else.
    for p in in_dir("/dev/dri", &["renderD"]) {
        let ok = fs::metadata(&p).is_ok_and(|m| Some(m.gid()) == group("render") && m.mode() & 0o777 == 0o660);
        println!("{} {} is for the group render", if ok { "ok" } else { "WRONG" }, p.display());
        bad += i32::from(!ok);
    }
    let mut theirs = in_dir("/dev/dri", &["card"]);
    theirs.extend(in_dir("/dev/snd", &["control", "pcm"]));
    theirs.push("/dev/uinput".into());
    for p in &theirs {
        let ok = has(p) == want;
        println!("{} {} {} account {who}'s", if ok { "ok" } else { "WRONG" }, p.display(), if has(p) { "is" } else { "isn't" });
        bad += i32::from(!ok);
    }
    if theirs.len() < 4 {
        println!("WRONG only {} devices to look at", theirs.len());
        bad += 1;
    }
    // Plugged in just now: a controller becomes theirs (or doesn't, when they aren't at the PC); a keyboard and a mouse never do.
    let axes = [(0, -32768, 32767, 0), (1, -32768, 32767, 0), (3, -32768, 32767, 0), (4, -32768, 32767, 0), (16, -1, 1, 0), (17, -1, 1, 0)];
    let kinds = [
        Kind { name: "Hearth test pad", bus: 3, ids: (0x045e, 0x028e), keys: vec![0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b], rel: &[], abs: &axes, props: &[], tag: "" },
        Kind { name: "Hearth test keyboard", bus: 0x11, ids: (1, 1), keys: (1..=88).collect(), rel: &[], abs: &[], props: &[], tag: "" },
        Kind { name: "Hearth test mouse", bus: 0x11, ids: (2, 1), keys: vec![0x110, 0x111, 0x112], rel: &[0, 1, 8], abs: &[], props: &[], tag: "" },
    ];
    let mut made = Vec::new();
    for (k, pad) in kinds.iter().zip([true, false, false]) {
        match pretend(k) {
            Ok(p) => made.push((k.name, pad, Path::new("/dev/input").join(&p.event), p)),
            Err(e) => {
                println!("WRONG a pretend {} couldn't be made: {e}", k.name);
                bad += 1;
            }
        }
    }
    out("/bin/udevadm", &["settle", "--timeout=10"]);
    for (name, pad, node, _) in &made {
        let should = *pad && want;
        // (the rights come a moment after the device)
        let ok = if should { until(10, || has(node)) } else { !has(node) };
        println!("{} {name}, plugged in now, {} account {who}'s", if ok { "ok" } else { "WRONG" }, if has(node) { "is" } else { "isn't" });
        bad += i32::from(!ok);
    }
    for p in in_dir("/dev", &["vd", "sd", "nvme", "mem", "kmsg"]).into_iter().chain(in_dir("/dev/input", &["event", "mouse", "mice", "js"])) {
        let info = out("/bin/udevadm", &["info", "--query=property", &format!("--name={}", p.display())]);
        let is = |k: &str| info.lines().any(|l| l == format!("ID_INPUT_{k}=1"));
        let pad = (is("JOYSTICK") || is("ACCELEROMETER") || is("TOUCHPAD")) && !is("KEYBOARD") && !is("MOUSE");
        if !named_rights(&p).is_empty() && !pad {
            let what: Vec<&str> = info.lines().filter(|l| l.starts_with("ID_INPUT") || l.contains("TAGS")).collect();
            println!("WRONG {} is handed to whoever is at the PC: {} {}", p.display(), read(format!("/sys/class/input/{}/device/name", p.file_name().unwrap_or_default().to_string_lossy())), what.join(" "));
            bad += 1;
        }
    }
    // Nor a typing keyboard's raw side, whoever made it.
    for p in in_dir("/dev", &["hidraw"]) {
        let part = format!("/sys/class/hidraw/{}/device/..", p.file_name().unwrap_or_default().to_string_lossy());
        if read(format!("{part}/bInterfaceProtocol")).trim() == "01" && (!named_rights(&p).is_empty() || fs::metadata(&p).is_ok_and(|m| m.mode() & 0o007 != 0)) {
            println!("WRONG {} is a keyboard's raw side, and it's handed to whoever is at the PC", p.display());
            bad += 1;
        }
    }
    // Nor through a group: everything under /dev/input is the group input's, so nobody who signs in may be in it.
    let in_it = read("/etc/group").lines().find(|l| l.starts_with("input:")).and_then(|l| l.rsplit(':').next().map(str::to_string)).unwrap_or_default();
    if !in_it.is_empty() {
        println!("WRONG {in_it} can read every keyboard (group input)");
        bad += 1;
    }
    i32::from(bad > 0)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, a, who, yes] = args.as_slice() {
        if a == "access" {
            std::process::exit(access(who.parse().unwrap_or(1000), yes == "yes"));
        }
    }
    let cmd = read("/proc/cmdline");
    let has = |w: &str| cmd.split_whitespace().any(|x| x == w);
    let mut c = Check { bad: Vec::new(), right: Vec::new() };
    c.is(until(25, || Path::new("/run/hearth/devices-ready").exists()), "the PC's parts are ready");
    c.is(fs::metadata("/run/udev/control").is_ok_and(|m| m.file_type().is_socket()), "udev is running");
    let rules = out("/bin/udevadm", &["verify", "--no-style"]);
    let failed = rules.lines().find_map(|l| l.trim().strip_prefix("Fail:")?.trim().parse::<u32>().ok());
    c.is(failed == Some(0), &format!("udev's rules are all right: {}", rules.lines().rev().take(6).collect::<Vec<_>>().join(" / ")));
    let named = list("/sys/bus/pci/devices").iter().any(|d| out("/bin/udevadm", &["info", "--query=property", &format!("--path=/sys/bus/pci/devices/{d}")]).contains("ID_VENDOR_FROM_DATABASE="));
    c.is(named, "the hardware database is read (a part's maker by name)");
    nodes(&mut c);
    kernel(&mut c);
    drivers(&mut c);
    input(&mut c);
    if has("hearth.test.devices=full") {
        disks(&mut c);
    }
    if has("hearth.test.sleep=1") {
        sleeping(&mut c);
    }
    println!("how long the start took: {}", read("/run/log/start-times").replace('\n', ", "));
    println!("{}: {} things right, {} wrong", if c.bad.is_empty() { "DEVICES-OK" } else { "DEVICES-WRONG" }, c.right.len(), c.bad.len());
    for b in &c.bad {
        println!("WRONG {b}");
    }
    // What's right too, a few to a line (what's shown of a check is cut after 80 lines).
    for r in c.right.chunks(3) {
        println!("ok {}", r.join(" | "));
    }
    std::process::exit(i32::from(!c.bad.is_empty()));
}
