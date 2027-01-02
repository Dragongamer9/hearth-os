//! Drivers: Hearth finds what's in the PC and loads its driver itself, in Rust (what udev and kmod do on other
//! Linux systems). Each device the kernel sees says what it is in a "modalias" (pci:v00001002d000015BF..., usb:...);
//! the kernel's build lists which driver goes with which (modules.alias) and what each one needs first
//! (modules.dep). hearth-init loads them all at start (coldplug), before the desktop, so the graphics card, Wi-Fi,
//! sound and pads are ready; hearth-devices then loads drivers for what's plugged in later (hotplug).
//!
//! A driver that misbehaves on a PC can be kept off with `module_blacklist=name,name` (the kernel's own) or
//! `modprobe.blacklist=name` on the start line, or a `blacklist name` line in /etc/modprobe.d; the start-up picture and
//! the screen (simpledrm) work without any of them. The files other Linux systems have for this are read as they are:
//! /usr/lib/modprobe.d and /etc/modprobe.d (options, blacklist, softdep), modules.softdep, and name.setting=value on the
//! start line. Several drivers load side by side: a graphics card that takes a second doesn't hold up the sound.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

/// The drivers this kernel has, read from /lib/modules/<version>.
pub struct Index {
    dir: PathBuf,
    /// The patterns, sorted by how they begin (pci, usb, acpi...): a device is only held against its own kind's.
    aliases: HashMap<String, Vec<(String, String)>>,
    deps: HashMap<String, (String, Vec<String>)>,
    builtin: HashSet<String>,
    rules: Rules,
}

/// What modprobe.d says: settings for drivers, drivers kept off, and what goes before or after another.
#[derive(Default, Debug)]
pub struct Rules {
    pub options: HashMap<String, String>,
    pub blacklist: HashSet<String>,
    pub before: HashMap<String, Vec<String>>,
    pub after: HashMap<String, Vec<String>>,
}

impl Rules {
    /// One modprobe.d file (or modules.softdep). Lines it doesn't know are passed over, as modprobe does.
    pub fn read(&mut self, text: &str) {
        for l in text.lines() {
            let mut w = l.split_whitespace();
            match (w.next(), w.next().map(|n| n.replace('-', "_"))) {
                (Some("options"), Some(name)) => {
                    let set = w.collect::<Vec<_>>().join(" ");
                    let o = self.options.entry(name).or_default();
                    if !o.is_empty() {
                        o.push(' ');
                    }
                    o.push_str(&set);
                }
                (Some("blacklist"), Some(name)) => {
                    self.blacklist.insert(name);
                }
                (Some("softdep"), Some(name)) => {
                    let mut to_before = true;
                    for x in w {
                        match x {
                            "pre:" => to_before = true,
                            "post:" => to_before = false,
                            m => {
                                let list = if to_before { &mut self.before } else { &mut self.after };
                                let v = list.entry(name.clone()).or_default();
                                let m = m.replace('-', "_");
                                if !v.contains(&m) {
                                    v.push(m);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The kernel's start line: `modprobe.blacklist=a,b` and `driver.setting=value`.
    pub fn read_cmdline(&mut self, text: &str) {
        for w in text.split_whitespace() {
            if let Some(list) = w.strip_prefix("modprobe.blacklist=").or_else(|| w.strip_prefix("module_blacklist=")) {
                self.blacklist.extend(list.split(',').filter(|n| !n.is_empty()).map(|n| n.replace('-', "_")));
                continue;
            }
            let key = w.split('=').next().unwrap_or("");
            if let Some((name, _)) = key.split_once('.') {
                self.read(&format!("options {name} {}", &w[name.len() + 1..]));
            }
        }
    }
}

/// How a modalias or a pattern begins, up to its first sign: "pci", "usb", "acpi", "hid".
fn kind(s: &str) -> String {
    s.chars().take_while(|c| c.is_ascii_alphanumeric()).collect()
}

/// A driver's name as the kernel knows it: the file name without .ko, "-" read as "_".
pub fn name_of(file: &str) -> String {
    let base = file.rsplit('/').next().unwrap_or(file);
    let base = base.split(".ko").next().unwrap_or(base);
    base.replace('-', "_")
}

/// The shell's patterns, the way modules.alias writes them: `*`, `?` and `[...]`.
pub fn matches(pattern: &str, text: &str) -> bool {
    fn go(p: &[u8], t: &[u8]) -> bool {
        let (mut pi, mut ti) = (0, 0);
        let (mut star, mut mark) = (None, 0);
        while ti < t.len() {
            if pi < p.len() {
                match p[pi] {
                    b'*' => {
                        star = Some(pi);
                        mark = ti;
                        pi += 1;
                        continue;
                    }
                    b'?' => {
                        pi += 1;
                        ti += 1;
                        continue;
                    }
                    b'[' => {
                        if let Some(end) = p[pi + 1..].iter().position(|&c| c == b']').map(|e| pi + 1 + e) {
                            let set = &p[pi + 1..end];
                            let (neg, set) = match set.first() {
                                Some(b'!') | Some(b'^') => (true, &set[1..]),
                                _ => (false, set),
                            };
                            let mut hit = false;
                            let mut i = 0;
                            while i < set.len() {
                                if i + 2 < set.len() && set[i + 1] == b'-' {
                                    hit |= set[i] <= t[ti] && t[ti] <= set[i + 2];
                                    i += 3;
                                } else {
                                    hit |= set[i] == t[ti];
                                    i += 1;
                                }
                            }
                            if hit != neg {
                                pi = end + 1;
                                ti += 1;
                                continue;
                            }
                        } else if p[pi] == t[ti] {
                            pi += 1;
                            ti += 1;
                            continue;
                        }
                    }
                    c if c == t[ti] => {
                        pi += 1;
                        ti += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            match star {
                Some(s) => {
                    pi = s + 1;
                    mark += 1;
                    ti = mark;
                }
                None => return false,
            }
        }
        p[pi..].iter().all(|&c| c == b'*')
    }
    go(pattern.as_bytes(), text.as_bytes())
}

impl Index {
    /// This kernel's list (uname's release), or None when the kernel has no drivers to load.
    pub fn load() -> Option<Index> {
        let mut u: libc::utsname = unsafe { std::mem::zeroed() };
        if unsafe { libc::uname(&mut u) } != 0 {
            return None;
        }
        let rel = unsafe { std::ffi::CStr::from_ptr(u.release.as_ptr()) }.to_string_lossy().into_owned();
        let mut ix = Self::from_dir(&Path::new("/lib/modules").join(rel))?;
        if let Some(o) = chromebook_sound(Path::new("/"), ix.rules.options.get("snd_intel_dspcfg").map_or("", String::as_str)) {
            ix.rules.read(&format!("options snd_intel_dspcfg {o}"));
        }
        Some(ix)
    }

    pub fn from_dir(dir: &Path) -> Option<Index> {
        let dep = std::fs::read_to_string(dir.join("modules.dep")).ok()?;
        let alias = std::fs::read_to_string(dir.join("modules.alias")).unwrap_or_default();
        let builtin = std::fs::read_to_string(dir.join("modules.builtin")).unwrap_or_default();
        let mut ix = Self::parse(dir, &dep, &alias, &builtin);
        ix.rules.read(&std::fs::read_to_string(dir.join("modules.softdep")).unwrap_or_default());
        // A file in /etc wins over one of the same name in /usr/lib, as everywhere on Linux.
        let mut files: std::collections::BTreeMap<std::ffi::OsString, PathBuf> = Default::default();
        for d in ["/usr/lib/modprobe.d", "/etc/modprobe.d"] {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                if e.path().extension().is_some_and(|x| x == "conf") {
                    files.insert(e.file_name(), e.path());
                }
            }
        }
        for f in files.values() {
            ix.rules.read(&std::fs::read_to_string(f).unwrap_or_default());
        }
        ix.rules.read_cmdline(&std::fs::read_to_string("/proc/cmdline").unwrap_or_default());
        Some(ix)
    }

    pub fn parse(dir: &Path, dep: &str, alias: &str, builtin: &str) -> Index {
        let mut deps = HashMap::new();
        for l in dep.lines() {
            let Some((file, needs)) = l.split_once(':') else { continue };
            let needs: Vec<String> = needs.split_whitespace().map(str::to_string).collect();
            deps.insert(name_of(file), (file.to_string(), needs));
        }
        let mut aliases: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for l in alias.lines() {
            let mut w = l.split_whitespace();
            if let (Some("alias"), Some(p), Some(m)) = (w.next(), w.next(), w.next()) {
                aliases.entry(kind(p)).or_default().push((p.to_string(), m.replace('-', "_")));
            }
        }
        let builtin = builtin.lines().map(name_of).collect();
        Index { dir: dir.to_path_buf(), aliases, deps, builtin, rules: Rules::default() }
    }

    /// The drivers for one device's modalias (several can claim it; each one checks the device itself).
    pub fn drivers_for(&self, modalias: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // Kinds written with a pattern in them ("acpi*:", "dmi*:") begin the same way; one that begins with a pattern is
        // held against everything.
        for (p, m) in self.aliases.get(&kind(modalias)).into_iter().chain(self.aliases.get("")).flatten() {
            if !out.contains(m) && matches(p, modalias) {
                out.push(m.clone());
            }
        }
        out
    }

    /// The files to load for a driver, in order: what it needs first (modules.dep lists the last one to load
    /// first), then the driver itself. Empty when it's built into the kernel.
    pub fn load_order(&self, name: &str) -> Vec<String> {
        let name = name.replace('-', "_");
        if self.builtin.contains(&name) {
            return Vec::new();
        }
        let Some((file, needs)) = self.deps.get(&name) else { return Vec::new() };
        let mut v: Vec<String> = needs.iter().rev().cloned().collect();
        v.push(file.clone());
        v
    }

    pub fn path(&self, file: &str) -> PathBuf {
        if file.starts_with('/') {
            PathBuf::from(file)
        } else {
            self.dir.join(file)
        }
    }
}

impl Index {
    /// Is this driver kept off (modprobe.d, the start line)? Asking for it by name still loads it.
    pub fn kept_off(&self, name: &str) -> bool {
        self.rules.blacklist.contains(name)
    }

    /// One more setting for a driver, after what the files say.
    pub fn set(&mut self, driver: &str, setting: &str) {
        self.rules.read(&format!("options {driver} {setting}"));
    }

    pub fn built_in(&self, name: &str) -> bool {
        self.builtin.contains(&name.replace('-', "_"))
    }

    /// Device files the kernel can make before their driver is loaded; opening one loads it (modules.devname: /dev/fuse,
    /// /dev/net/tun, /dev/kvm...): (name, is it a block device, major, minor).
    pub fn device_files(&self) -> Vec<(String, bool, u32, u32)> {
        parse_devname(&std::fs::read_to_string(self.dir.join("modules.devname")).unwrap_or_default())
    }
}

/// Intel's sound chips whose Chromebooks need the sound processor's driver (SOF): Gemini Lake to Panther Lake
/// (sound/hda/core/intel-dsp-config.c, the ones marked "Google Chromebooks"; older ones have another driver).
const SOF_CHROMEBOOKS: &[&str] = &[
    "0x3198", "0x9dc8", "0x02c8", "0x06c8", "0x34c8", "0x4dc8", "0xa0c8", "0x51c8", "0x51c9", "0x51ca", "0x51cb", "0x51cc", "0x51cd", "0x54c8", "0x7e28", "0xa828", "0xe428",
];

/// A Chromebook's speakers hang off the sound processor. The kernel only sees that it's one when the maker is "Google", and
/// HP's own firmware says "HP": then the plain driver took the chip, and there was HDMI and nothing else (the BLOOGUARD's log,
/// Dec 24, 2026). Hearth looks at the firmware's name instead. What somebody set themselves (`set`) stays.
pub fn chromebook_sound(root: &Path, set: &str) -> Option<&'static str> {
    if set.contains("dsp_driver") || !crate::touch::chromebook(root) {
        return None;
    }
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    std::fs::read_dir(root.join("sys/bus/pci/devices"))
        .ok()?
        .flatten()
        .any(|d| read(d.path().join("vendor")) == "0x8086" && SOF_CHROMEBOOKS.contains(&read(d.path().join("device")).as_str()))
        .then_some("dsp_driver=3")
}

/// modules.devname's lines: "tun net/tun c10:200".
pub fn parse_devname(text: &str) -> Vec<(String, bool, u32, u32)> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut w = l.split_whitespace().skip(1);
            let (name, num) = (w.next()?, w.next()?);
            let block = num.starts_with('b');
            let (major, minor) = num.get(1..)?.split_once(':')?;
            Some((name.to_string(), block, major.parse().ok()?, minor.parse().ok()?))
        })
        .collect()
}

/// Makes those device files under /dev (only the ones that aren't there). udev gives them their owners.
pub fn make_device_files(ix: &Index) -> usize {
    let mut made = 0;
    for (name, block, major, minor) in ix.device_files() {
        let path = Path::new("/dev").join(&name);
        if path.exists() || name.contains("..") {
            continue;
        }
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let Ok(c) = CString::new(path.to_string_lossy().as_bytes()) else { continue };
        let kind = if block { libc::S_IFBLK } else { libc::S_IFCHR };
        if unsafe { libc::mknod(c.as_ptr(), kind | 0o600, libc::makedev(major, minor)) } == 0 {
            made += 1;
        }
    }
    made
}

/// Is this driver in the kernel already (loaded, or built in)?
pub fn loaded(name: &str) -> bool {
    Path::new("/sys/module").join(name.replace('-', "_")).exists()
}

/// Loads one driver file into the kernel (finit_module) with its settings. Already there counts as loaded.
pub fn insert(path: &Path, options: &str) -> Result<(), String> {
    let name = name_of(&path.to_string_lossy());
    if loaded(&name) {
        return Ok(());
    }
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    use std::os::fd::AsRawFd;
    let options = CString::new(options).unwrap_or_default();
    // Compressed drivers are unpacked by the kernel itself (MODULE_INIT_COMPRESSED_FILE = 4).
    let flags = if path.extension().is_some_and(|e| e == "xz" || e == "zst" || e == "gz") { 4 } else { 0 };
    let r = unsafe { libc::syscall(libc::SYS_finit_module, f.as_raw_fd(), options.as_ptr(), flags) };
    if r == 0 {
        return Ok(());
    }
    match std::io::Error::last_os_error() {
        e if e.raw_os_error() == Some(libc::EEXIST) => Ok(()),
        e => Err(format!("{name}: {e}")),
    }
}

/// Takes a driver out of the kernel again. One that isn't in counts as done.
pub fn remove(name: &str) -> Result<(), String> {
    if !loaded(name) {
        return Ok(());
    }
    let c = CString::new(name.replace('-', "_")).unwrap_or_default();
    if unsafe { libc::syscall(libc::SYS_delete_module, c.as_ptr(), libc::O_NONBLOCK) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

/// Loads a driver with what it needs first. Returns the ones newly loaded and what went wrong.
pub fn load(ix: &Index, name: &str) -> (Vec<String>, Vec<String>) {
    let mut asked = HashSet::new();
    load_with(ix, name, &mut asked)
}

fn load_with(ix: &Index, name: &str, asked: &mut HashSet<String>) -> (Vec<String>, Vec<String>) {
    let (mut done, mut bad) = (Vec::new(), Vec::new());
    let name = name.replace('-', "_");
    if !asked.insert(name.clone()) {
        return (done, bad);
    }
    // What should go before it, when it's there at all (softdep): a missing one never stops the driver.
    for b in ix.rules.before.get(&name).into_iter().flatten() {
        done.extend(load_with(ix, b, asked).0);
    }
    for file in ix.load_order(&name) {
        let n = name_of(&file);
        if loaded(&n) {
            continue;
        }
        match insert(&ix.path(&file), ix.rules.options.get(&n).map(String::as_str).unwrap_or("")) {
            Ok(()) => done.push(n),
            // "No such device": the driver looked and this part isn't one of its own. Nothing's wrong.
            Err(e) if e.ends_with("(os error 19)") => break,
            Err(e) => {
                bad.push(e);
                break;
            }
        }
    }
    for a in ix.rules.after.get(&name).into_iter().flatten() {
        done.extend(load_with(ix, a, asked).0);
    }
    (done, bad)
}

/// Every device's modalias under /sys/devices (the files are read, links aren't followed).
pub fn modaliases(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file() && e.file_name() == "modalias" {
                if let Ok(s) = std::fs::read_to_string(e.path()) {
                    let s = s.trim().to_string();
                    if !s.is_empty() && !out.contains(&s) {
                        out.push(s);
                    }
                }
            }
        }
    }
    out
}

/// What a pass of loading did.
#[derive(Default)]
pub struct Report {
    pub loaded: Vec<String>,
    pub problems: Vec<String>,
}

/// Loads the drivers for one modalias.
pub fn for_device(ix: &Index, modalias: &str, report: &mut Report) {
    for d in ix.drivers_for(modalias) {
        if loaded(&d) || ix.kept_off(&d) {
            continue;
        }
        let (done, bad) = load(ix, &d);
        report.loaded.extend(done);
        for b in bad {
            if !report.problems.contains(&b) {
                report.problems.push(b);
            }
        }
    }
}

/// Coldplug: drivers for everything in the PC, several at a time. A driver can bring new devices (a USB controller brings
/// what's plugged into it), so it looks again until nothing new turns up.
pub fn coldplug(ix: &Index) -> Report {
    let mut report = Report::default();
    let mut seen: HashSet<String> = HashSet::new();
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(2, 8);
    for _ in 0..6 {
        let fresh: Vec<String> = modaliases(Path::new("/sys/devices")).into_iter().filter(|m| seen.insert(m.clone())).collect();
        if fresh.is_empty() {
            break;
        }
        // Each driver once, in the order its part was found.
        let mut want: VecDeque<String> = VecDeque::new();
        for m in &fresh {
            for d in ix.drivers_for(m) {
                if !want.contains(&d) && !loaded(&d) && !ix.kept_off(&d) {
                    want.push_back(d);
                }
            }
        }
        let r = side_by_side(want, workers, &|d| load(ix, d));
        report.loaded.extend(r.loaded);
        for b in r.problems {
            if !report.problems.contains(&b) {
                report.problems.push(b);
            }
        }
        // Give new devices a moment to show up in /sys.
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    report
}

/// Runs `load` for every name with `workers` at a time.
pub fn side_by_side(want: VecDeque<String>, workers: usize, load: &(dyn Fn(&str) -> (Vec<String>, Vec<String>) + Sync)) -> Report {
    let queue = Mutex::new(want);
    let report = Mutex::new(Report::default());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let next = queue.lock().ok().and_then(|mut q| q.pop_front());
                let Some(name) = next else { break };
                let (done, bad) = load(&name);
                if let Ok(mut r) = report.lock() {
                    // two drivers that need the same one: the kernel loads it once, and it's said once
                    for d in done {
                        if !r.loaded.contains(&d) {
                            r.loaded.push(d);
                        }
                    }
                    r.problems.extend(bad);
                }
            });
        }
    });
    report.into_inner().unwrap_or_default()
}

/// Loading for what's plugged in later, off the thread that listens: a driver that takes seconds never makes it miss news.
#[derive(Default)]
pub struct Queue {
    list: Mutex<VecDeque<String>>,
    more: Condvar,
}

impl Queue {
    pub fn push(&self, modalias: String) {
        if let Ok(mut q) = self.list.lock() {
            if !q.contains(&modalias) {
                q.push_back(modalias);
                self.more.notify_one();
            }
        }
    }

    /// The next one; waits (asleep) until there is one.
    pub fn next(&self) -> Option<String> {
        let mut q = self.list.lock().ok()?;
        loop {
            if let Some(m) = q.pop_front() {
                return Some(m);
            }
            q = self.more.wait(q).ok()?;
        }
    }
}

/// One uevent from the kernel ("add@/devices/...\0ACTION=add\0MODALIAS=...\0..."): its settings.
pub fn uevent(msg: &[u8]) -> Option<(String, HashMap<String, String>)> {
    let mut parts = msg.split(|&b| b == 0).filter(|p| !p.is_empty());
    let head = String::from_utf8_lossy(parts.next()?).into_owned();
    if !head.contains('@') {
        return None;
    }
    let mut env = HashMap::new();
    for p in parts {
        let s = String::from_utf8_lossy(p);
        if let Some((k, v)) = s.split_once('=') {
            env.insert(k.to_string(), v.to_string());
        }
    }
    Some((head, env))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_like_modules_alias_writes_them() {
        assert!(matches("pci:v00001002d*sv*sd*bc03sc*i*", "pci:v00001002d000015BFsv00001043sd00001E12bc03sc00i00"));
        assert!(!matches("pci:v00001002d*sv*sd*bc03sc*i*", "pci:v00008086d000015BFsv00001043sd00001E12bc03sc00i00"));
        assert!(matches("usb:v045Ep02EAd*dc*dsc*dp*ic*isc*ip*in*", "usb:v045Ep02EAd0408dcFFdscFFdpFFicFFisc47ip01in00"));
        assert!(matches("acpi*:PNP0C0A:*", "acpi:PNP0C0A:"));
        assert!(matches("hid:b0003g*v0000054Cp00000CE6", "hid:b0003g0001v0000054Cp00000CE6"));
        assert!(matches("dmi*:svn[Aa][Ss][Uu][Ss]*:", "dmi:bvnAmerican:svnASUSTeKCOMPUTERINC.:pnROG:"));
        assert!(!matches("dmi*:svn[!A]*:", "dmi:svnASUS:"));
    }

    #[test]
    fn drivers_load_after_what_they_need() {
        let ix = Index::parse(
            Path::new("/lib/modules/x"),
            "kernel/drivers/gpu/drm/amd/amdgpu/amdgpu.ko: kernel/drivers/gpu/drm/drm_exec.ko kernel/drivers/gpu/drm/drm_buddy.ko\nkernel/drivers/gpu/drm/drm_exec.ko:\nkernel/drivers/gpu/drm/drm_buddy.ko:\nkernel/sound/pci/hda/snd-hda-intel.ko:\n",
            "alias pci:v00001002d*sv*sd*bc03sc*i* amdgpu\nalias pci:v*d*sv*sd*bc04sc03i* snd_hda_intel\nalias pci:v*d*sv*sd*bc04sc03i* snd-hda-intel\n",
            "kernel/drivers/gpu/drm/virtio/virtio-gpu.ko\n",
        );
        assert_eq!(ix.drivers_for("pci:v00001002d000015BFsv0sd0bc03sc00i00"), vec!["amdgpu"]);
        assert_eq!(ix.drivers_for("pci:v00008086d0sv0sd0bc04sc03i00"), vec!["snd_hda_intel"]);
        assert_eq!(
            ix.load_order("amdgpu"),
            vec!["kernel/drivers/gpu/drm/drm_buddy.ko", "kernel/drivers/gpu/drm/drm_exec.ko", "kernel/drivers/gpu/drm/amd/amdgpu/amdgpu.ko"]
        );
        assert!(ix.load_order("virtio_gpu").is_empty());
        assert_eq!(name_of("kernel/sound/pci/hda/snd-hda-intel.ko.xz"), "snd_hda_intel");
    }

    #[test]
    fn uevents_are_read() {
        let m = b"add@/devices/pci0000:00/0000:00:14.0/usb1/1-1\0ACTION=add\0DEVPATH=/devices/pci0000:00/0000:00:14.0/usb1/1-1\0SUBSYSTEM=usb\0MODALIAS=usb:v045Ep02EAd0408dcFFdscFFdpFFicFFisc47ip01in00\0";
        let (head, env) = uevent(m).unwrap();
        assert!(head.starts_with("add@"));
        assert_eq!(env["ACTION"], "add");
        assert!(env["MODALIAS"].starts_with("usb:v045E"));
        assert!(uevent(b"libudev\0junk").is_none());
    }

    #[test]
    fn modprobe_d_is_read_as_modprobe_reads_it() {
        let mut r = Rules::default();
        r.read("# a note\nsoftdep xpad pre: usbhid hid-generic post: ff-memless\noptions mt7921e disable_aspm=Y\nblacklist pcspkr\noptions mt7921e debug=1\ninstall foo /bin/true\n");
        r.read_cmdline("quiet snd-hda-intel.power_save=1 root=PARTUUID=1.2 modprobe.blacklist=nouveau,radeon module_blacklist=xe");
        assert_eq!(r.before["xpad"], ["usbhid", "hid_generic"]);
        assert_eq!(r.after["xpad"], ["ff_memless"]);
        assert_eq!(r.options["mt7921e"], "disable_aspm=Y debug=1");
        assert_eq!(r.options["snd_hda_intel"], "power_save=1");
        assert!(["pcspkr", "nouveau", "radeon", "xe"].iter().all(|m| r.blacklist.contains(*m)));
        assert!(!r.options.contains_key("root"));
    }

    #[test]
    fn a_chromebook_gets_the_sound_processors_driver_whoever_made_it() {
        let d = std::env::temp_dir().join(format!("hearth-cros-sound-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |p: &str, t: &str| {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), t).unwrap();
        };
        // HP's Gemini Lake Chromebook, as its own firmware describes it
        put("sys/class/dmi/id/sys_vendor", "HP\n");
        put("sys/class/dmi/id/bios_version", "Google_Bloog.11297.349.0\n");
        put("sys/bus/pci/devices/0000:00:0e.0/vendor", "0x8086\n");
        put("sys/bus/pci/devices/0000:00:0e.0/device", "0x3198\n");
        assert_eq!(chromebook_sound(&d, ""), Some("dsp_driver=3"));
        assert_eq!(chromebook_sound(&d, "dsp_driver=1"), None);
        // the same chip in an ordinary laptop, and an older Chromebook's
        put("sys/class/dmi/id/bios_version", "F.42\n");
        assert_eq!(chromebook_sound(&d, ""), None);
        put("sys/class/dmi/id/bios_version", "Google_Coral.10068.113.0\n");
        put("sys/bus/pci/devices/0000:00:0e.0/device", "0x5a98\n");
        assert_eq!(chromebook_sound(&d, ""), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn device_files_are_read_from_modules_devname() {
        let v = parse_devname("# Device nodes to trigger on-demand module loading.\ntun net/tun c10:200\nloop loop-control c10:237\nsg x\nmd md0 b9:0\n");
        assert_eq!(v, vec![("net/tun".to_string(), false, 10, 200), ("loop-control".to_string(), false, 10, 237), ("md0".to_string(), true, 9, 0)]);
    }

    #[test]
    fn side_by_side_loads_each_once_and_tells_everything() {
        let want: VecDeque<String> = (0..40).map(|n| format!("d{n}")).collect();
        let r = side_by_side(want, 4, &|n| if n == "d7" { (vec![], vec!["d7: no".into()]) } else { (vec!["shared".into(), n.to_string()], vec![]) });
        assert_eq!(r.loaded.len(), 40);
        assert_eq!(r.problems, ["d7: no"]);
    }
}
