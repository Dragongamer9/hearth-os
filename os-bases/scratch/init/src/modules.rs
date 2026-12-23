//! Drivers: Hearth finds what's in the PC and loads its driver itself, in Rust (what udev and kmod do on other
//! Linux systems). Each device the kernel sees says what it is in a "modalias" (pci:v00001002d000015BF..., usb:...);
//! the kernel's build lists which driver goes with which (modules.alias) and what each one needs first
//! (modules.dep). hearth-init loads them all at start (coldplug), before the desktop, so the graphics card, Wi-Fi,
//! sound and pads are ready; hearth-devices then loads drivers for what's plugged in later (hotplug).
//!
//! A driver that misbehaves on a PC can be kept off with the kernel's own `module_blacklist=name,name` on the start
//! line; the start-up picture and the screen (simpledrm) work without any of them.

use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::path::{Path, PathBuf};

/// The drivers this kernel has, read from /lib/modules/<version>.
pub struct Index {
    dir: PathBuf,
    aliases: Vec<(String, String)>,
    deps: HashMap<String, (String, Vec<String>)>,
    builtin: HashSet<String>,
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
        Self::from_dir(&Path::new("/lib/modules").join(rel))
    }

    pub fn from_dir(dir: &Path) -> Option<Index> {
        let dep = std::fs::read_to_string(dir.join("modules.dep")).ok()?;
        let alias = std::fs::read_to_string(dir.join("modules.alias")).unwrap_or_default();
        let builtin = std::fs::read_to_string(dir.join("modules.builtin")).unwrap_or_default();
        Some(Self::parse(dir, &dep, &alias, &builtin))
    }

    pub fn parse(dir: &Path, dep: &str, alias: &str, builtin: &str) -> Index {
        let mut deps = HashMap::new();
        for l in dep.lines() {
            let Some((file, needs)) = l.split_once(':') else { continue };
            let needs: Vec<String> = needs.split_whitespace().map(str::to_string).collect();
            deps.insert(name_of(file), (file.to_string(), needs));
        }
        let aliases = alias
            .lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                (w.next() == Some("alias")).then_some(())?;
                Some((w.next()?.to_string(), w.next()?.replace('-', "_")))
            })
            .collect();
        let builtin = builtin.lines().map(name_of).collect();
        Index { dir: dir.to_path_buf(), aliases, deps, builtin }
    }

    /// The drivers for one device's modalias (several can claim it; each one checks the device itself).
    pub fn drivers_for(&self, modalias: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (p, m) in &self.aliases {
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

/// Is this driver in the kernel already (loaded, or built in)?
pub fn loaded(name: &str) -> bool {
    Path::new("/sys/module").join(name.replace('-', "_")).exists()
}

/// Loads one driver file into the kernel (finit_module). Already there counts as loaded.
pub fn insert(path: &Path) -> Result<(), String> {
    let name = name_of(&path.to_string_lossy());
    if loaded(&name) {
        return Ok(());
    }
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    use std::os::fd::AsRawFd;
    let empty = CString::new("").unwrap();
    // Compressed drivers are unpacked by the kernel itself (MODULE_INIT_COMPRESSED_FILE = 4).
    let flags = if path.extension().is_some_and(|e| e == "xz" || e == "zst" || e == "gz") { 4 } else { 0 };
    let r = unsafe { libc::syscall(libc::SYS_finit_module, f.as_raw_fd(), empty.as_ptr(), flags) };
    if r == 0 {
        return Ok(());
    }
    match std::io::Error::last_os_error() {
        e if e.raw_os_error() == Some(libc::EEXIST) => Ok(()),
        e => Err(format!("{name}: {e}")),
    }
}

/// Loads a driver with what it needs first. Returns the ones newly loaded and what went wrong.
pub fn load(ix: &Index, name: &str) -> (Vec<String>, Vec<String>) {
    let (mut done, mut bad) = (Vec::new(), Vec::new());
    for file in ix.load_order(name) {
        let n = name_of(&file);
        if loaded(&n) {
            continue;
        }
        match insert(&ix.path(&file)) {
            Ok(()) => done.push(n),
            Err(e) => {
                bad.push(e);
                break;
            }
        }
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
        if loaded(&d) {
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

/// Coldplug: drivers for everything in the PC. A driver can bring new devices (a USB controller brings what's
/// plugged into it), so it looks again until nothing new turns up.
pub fn coldplug(ix: &Index) -> Report {
    let mut report = Report::default();
    let mut seen: HashSet<String> = HashSet::new();
    for _ in 0..6 {
        let fresh: Vec<String> = modaliases(Path::new("/sys/devices")).into_iter().filter(|m| seen.insert(m.clone())).collect();
        if fresh.is_empty() {
            break;
        }
        for m in fresh {
            for_device(ix, &m, &mut report);
        }
        // Give new devices a moment to show up in /sys.
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    report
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

/// The same uevent without the kernel's first line, the way libudev-zero reads it (for libinput: pads and mice
/// plugged in later): KEY=value, each ending in \0.
pub fn rebroadcast_body(msg: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in msg.split(|&b| b == 0).filter(|p| !p.is_empty()).skip(1) {
        out.extend_from_slice(p);
        out.push(0);
    }
    out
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
    fn uevents_are_read_and_passed_on_without_the_kernels_first_line() {
        let m = b"add@/devices/pci0000:00/0000:00:14.0/usb1/1-1\0ACTION=add\0DEVPATH=/devices/pci0000:00/0000:00:14.0/usb1/1-1\0SUBSYSTEM=usb\0MODALIAS=usb:v045Ep02EAd0408dcFFdscFFdpFFicFFisc47ip01in00\0";
        let (head, env) = uevent(m).unwrap();
        assert!(head.starts_with("add@"));
        assert_eq!(env["ACTION"], "add");
        assert!(env["MODALIAS"].starts_with("usb:v045E"));
        let body = rebroadcast_body(m);
        assert!(body.starts_with(b"ACTION=add\0"));
        assert!(!body.windows(4).any(|w| w == b"add@"));
        assert!(uevent(b"libudev\0junk").is_none());
    }
}
