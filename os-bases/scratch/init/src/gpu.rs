//! Nvidia's own driver: a layer in the system (/usr/share/hearth/layers/nvidia-*.sqfs, games/nvidia-layer.sh) that only
//! goes on top on a PC with a card it supports. Everywhere else, and whenever it doesn't work, the kernel's nouveau and
//! Mesa's NVK draw for the card.
//!
//! It must never leave a PC without a screen:
//!  - it can't be put on top, or it isn't made for the kernel that's running (one from the Hearth Store): this start
//!    goes on without it;
//!  - it's on top but its driver doesn't take the card: the same start loads nouveau instead (`after_drivers`);
//!  - its driver takes the card but nothing gets to the screen (/run/hearth/started-ok): the next start goes without it.
//!
//! After one that failed it's tried once more, and then left off until another version of it comes or a person asks
//! (hearth-graphics again). What happened is in /run/hearth/graphics.json, and is said on the desktop.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::{etc, layers, modules};

pub const LAYERS: &str = "/usr/share/hearth/layers";
/// The cards the driver's open kernel side supports, from Nvidia's own list: "2F04 NVIDIA GeForce RTX 5070".
pub const CARDS: &str = "/usr/share/hearth/nvidia-cards";
/// What's remembered between starts.
pub const KEPT: &str = "/data/system/graphics.json";
/// This start.
pub const NOW: &str = "/run/hearth/graphics.json";
/// How many starts in a row may go wrong before it's left off.
const TRIES: u64 = 2;

static LOCK: Mutex<()> = Mutex::new(());

/// What's remembered of a driver between starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub version: String,
    /// A start with it began and hasn't been seen on the screen yet.
    pub trying: bool,
    /// Starts in a row that went wrong.
    pub failed: u64,
    /// A person picked the open driver (hearth-graphics open).
    pub open: bool,
    /// What went wrong last.
    pub why: String,
}

impl Kept {
    pub fn read(f: &Path) -> Kept {
        // The copy when the file can't be read; neither: nothing is known, as if the driver had never been tried.
        let one = |f: &Path| std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object);
        let v = one(f).or_else(|| one(&f.with_extension("bak"))).unwrap_or_default();
        Kept {
            version: v["version"].as_str().unwrap_or("").into(),
            trying: v["trying"].as_bool().unwrap_or(false),
            failed: v["failed"].as_u64().unwrap_or(0),
            open: v["open"].as_bool().unwrap_or(false),
            why: v["why"].as_str().unwrap_or("").into(),
        }
    }

    pub fn write(&self, f: &Path) -> std::io::Result<()> {
        let v = json!({"version": self.version, "trying": self.trying, "failed": self.failed, "open": self.open, "why": self.why}).to_string() + "\n";
        etc::replace(&f.with_extension("bak"), &v, 0o644)?;
        etc::replace(f, &v, 0o644)
    }

    /// Whether this start uses the driver; Err says why not.
    pub fn decide(&mut self, version: &str) -> Result<(), String> {
        if self.version != version {
            // Another version: whatever went wrong with the last one doesn't count.
            *self = Kept { version: version.into(), open: self.open, ..Default::default() };
        }
        if self.open {
            return Err("you picked the open driver".into());
        }
        if self.trying {
            self.trying = false;
            self.failed += 1;
            self.why = "the last start with it never got to the screen".into();
            return Err(self.why.clone());
        }
        if self.failed >= TRIES {
            return Err(format!("it went wrong {} times ({})", self.failed, self.why));
        }
        Ok(())
    }
}

/// The graphics card the driver supports, by name, or None. `pretend`: the build machines', which have none
/// (hearth.test.nvidia=card: it isn't really there; =black: the driver takes it, and whether a screen comes is the test's).
pub fn supported_card(pci: &Path, cards: &str, pretend: bool) -> Option<String> {
    if pretend {
        return Some("a pretend Nvidia card (a test)".into());
    }
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().trim_start_matches("0x").to_uppercase();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(pci).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter().filter(|d| read(d.join("vendor")) == "10DE" && read(d.join("class")).starts_with("03")).find_map(|d| {
        let id = read(d.join("device"));
        cards.lines().find_map(|l| l.split_once(' ').filter(|(i, _)| i.eq_ignore_ascii_case(&id)).map(|(_, n)| n.trim().to_string()))
    })
}

/// "nvidia-620.73.04-7.3.11.sqfs": its version, when it's for kernel `release`.
pub fn version_for(file: &str, release: &str) -> Option<String> {
    file.strip_prefix("nvidia-")?.strip_suffix(".sqfs")?.strip_suffix(release)?.strip_suffix('-').map(str::to_string)
}

pub fn release() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string()
}

fn cmdline(word: &str) -> bool {
    std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == word)
}

/// What this start draws with, for the desktop, Settings and Send logs.
fn now(driver: &str, version: &str, card: &str, why: &str) {
    let _ = std::fs::write(NOW, json!({"driver": driver, "version": version, "card": card, "why": why}).to_string() + "\n");
}

pub fn current() -> Value {
    std::fs::read_to_string(NOW).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The layer to put on top at this start.
pub struct Choice {
    pub file: PathBuf,
    pub version: String,
    pub card: String,
    kept: Kept,
}

/// Looks at the card and at how the last starts went. `store`: the Hearth Store's copy, when this start has one. None: no
/// Nvidia card it supports, or it isn't to be used (said).
pub fn choose(store: Option<&layers::Layer>, say: &dyn Fn(&str)) -> Option<Choice> {
    let cards = std::fs::read_to_string(CARDS).unwrap_or_default();
    let card = supported_card(Path::new("/sys/bus/pci/devices"), &cards, cmdline("hearth.test.nvidia=card") || cmdline("hearth.test.nvidia=black"))?;
    let rel = release();
    let skip = |version: &str, why: &str| {
        say(&format!("graphics: {card}: the open driver (nouveau) is used, not Nvidia's own: {why}"));
        now("nouveau", version, &card, why);
        None
    };
    let files = std::fs::read_dir(LAYERS).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let mut have: Vec<(String, PathBuf)> = files.filter_map(|f| version_for(&f, &rel).map(|v| (v, Path::new(LAYERS).join(f)))).collect();
    have.sort();
    if let Some(l) = store {
        match layers::check(Path::new(layers::SYSTEM), l, false) {
            Ok(f) => have.push((l.version.clone(), f)),
            Err(e) => say(&format!("{e}: the copy Hearth came with is used")),
        }
    }
    let Some((version, file)) = have.pop() else { return skip("", &format!("there's none for this kernel ({rel})")) };
    if cmdline("hearth.nvidia=0") {
        return skip(&version, "it's off for this start (hearth.nvidia=0)");
    }
    if cmdline("hearth.safe=1") {
        return skip(&version, "safe graphics was picked for this start");
    }
    // Without a place to remember a start that went wrong, one could go wrong for ever.
    if !crate::crash::mounted("/data") || std::fs::create_dir_all("/data/system").is_err() {
        return skip(&version, "the data partition isn't open");
    }
    let mut kept = Kept::read(Path::new(KEPT));
    let before = kept.clone();
    match kept.decide(&version) {
        Ok(()) => Some(Choice { file, version, card, kept }),
        Err(why) => {
            if kept != before {
                let _ = kept.write(Path::new(KEPT));
            }
            skip(&version, &why)
        }
    }
}

impl Choice {
    /// From now on this start counts as a try, until something is on the screen.
    pub fn used(&self) -> std::io::Result<()> {
        Kept { trying: true, ..self.kept.clone() }.write(Path::new(KEPT))?;
        now("nvidia", &self.version, &self.card, "");
        Ok(())
    }

    /// It can't be put on top.
    pub fn not_used(&self, why: &str) {
        let _ = Kept { trying: false, failed: self.kept.failed + 1, why: why.into(), ..self.kept.clone() }.write(Path::new(KEPT));
        now("nouveau", &self.version, &self.card, why);
    }
}

/// Nothing could be put on top at this start, so the driver isn't either; that's no fault of its own.
pub fn not_on_top(why: &str) {
    let n = current();
    if n["driver"] == "nvidia" {
        let _ = Kept { trying: false, ..Kept::read(Path::new(KEPT)) }.write(Path::new(KEPT));
        now("nouveau", n["version"].as_str().unwrap_or(""), n["card"].as_str().unwrap_or(""), why);
    }
}

fn has_card(driver: &str) -> bool {
    crate::graphics::cards().iter().any(|(_, d)| d == driver)
}

/// Once the drivers are loaded: does Nvidia's have the card? If not, it's taken out and nouveau loaded, in this start.
pub fn after_drivers(ix: &modules::Index, say: &dyn Fn(&str)) {
    let n = current();
    if n["driver"] != "nvidia" {
        return;
    }
    if cmdline("hearth.test.nvidia=black") {
        say("graphics: a test: Nvidia's driver took the card");
        return;
    }
    let (version, card) = (n["version"].as_str().unwrap_or(""), n["card"].as_str().unwrap_or(""));
    let mut wrong = Vec::new();
    for m in ["nvidia", "nvidia_modeset", "nvidia_drm", "nvidia_uvm"] {
        wrong.extend(modules::load(ix, m).1);
        if m == "nvidia" && !modules::loaded(m) {
            break;
        }
    }
    for _ in 0..50 {
        if !modules::loaded("nvidia_drm") || has_card("nvidia") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if has_card("nvidia") {
        // Its device files (/dev/nvidia0, -modeset, -uvm), by Nvidia's own small program for that.
        let _ = std::process::Command::new("/usr/bin/nvidia-modprobe").args(["-c0", "-m", "-u"]).status();
        say(&format!("graphics: {card}: Nvidia's own driver {version}"));
        return;
    }
    let why = if modules::loaded("nvidia") { "its driver loaded but gave no screen".to_string() } else if wrong.is_empty() { "its driver found no card it can use".into() } else { format!("its driver didn't load ({})", wrong.join("; ")) };
    for m in ["nvidia_uvm", "nvidia_drm", "nvidia_modeset", "nvidia"] {
        if let Err(e) = modules::remove(m) {
            say(&format!("graphics: couldn't take {m} out: {e}"));
        }
    }
    let (done, bad) = modules::load(ix, "nouveau");
    let _guard = LOCK.lock();
    let mut k = Kept::read(Path::new(KEPT));
    k.trying = false;
    k.failed += 1;
    k.why = why.clone();
    let _ = k.write(Path::new(KEPT));
    now("nouveau", version, card, &why);
    crate::early::problem(say, &format!("NVIDIA-FELL-BACK: {card}: {why}; the open driver (nouveau) is used instead ({})", if bad.is_empty() { format!("loaded {}", if done.is_empty() { "already".into() } else { done.join(", ") }) } else { bad.join("; ") }));
}

/// Hearth is on the screen: a start with the driver went well.
pub fn came_up() {
    // The drivers are loaded side by side with everything else: what they did comes first.
    for _ in 0..600 {
        if Path::new("/run/hearth/drivers-loaded").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if current()["driver"] != "nvidia" {
        return;
    }
    let _guard = LOCK.lock();
    let mut k = Kept::read(Path::new(KEPT));
    if k.trying || k.failed > 0 {
        k.trying = false;
        k.failed = 0;
        k.why = String::new();
        let _ = k.write(Path::new(KEPT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: &str = "620.73.04";

    /// One start: does it use the driver, and does it get to the screen?
    fn start(k: &mut Kept, up: bool) -> bool {
        let used = k.decide(V).is_ok();
        if used {
            k.trying = !up;
            if up {
                k.failed = 0;
            }
        }
        used
    }

    #[test]
    fn a_driver_that_gives_no_screen_is_left_off_after_two_tries() {
        let mut k = Kept::default();
        assert!(start(&mut k, false));
        assert!(!start(&mut k, true), "the start after a bad one goes without it");
        assert!(start(&mut k, false), "it's tried once more");
        for _ in 0..5 {
            assert!(!start(&mut k, true));
        }
        assert!(k.decide(V).unwrap_err().contains("2 times"));
        // another version gets its own chance
        assert!(k.decide("630.1").is_ok());
    }

    #[test]
    fn one_bad_start_then_a_good_one_is_forgotten() {
        let mut k = Kept::default();
        for _ in 0..4 {
            assert!(start(&mut k, false));
            assert!(!start(&mut k, true));
            assert!(start(&mut k, true));
            assert_eq!(k.failed, 0);
        }
    }

    #[test]
    fn the_open_driver_when_picked_stays_picked() {
        let mut k = Kept { open: true, ..Default::default() };
        assert!(k.decide(V).is_err() && k.decide("630.1").is_err());
    }

    #[test]
    fn it_is_only_for_cards_it_supports() {
        let d = std::env::temp_dir().join(format!("hearth-gpu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let dev = |n: &str, v: &str, id: &str, class: &str| {
            std::fs::create_dir_all(d.join(n)).unwrap();
            for (f, t) in [("vendor", v), ("device", id), ("class", class)] {
                std::fs::write(d.join(n).join(f), format!("0x{t}\n")).unwrap();
            }
        };
        let list = "2F04 NVIDIA GeForce RTX 5070\n2520 NVIDIA GeForce RTX 3060 Laptop GPU\n";
        dev("0000:00:02.0", "8086", "2f04", "030000");
        dev("0000:01:00.1", "10de", "2f04", "040300");
        assert_eq!(supported_card(&d, list, false), None, "another maker's card, and the card's sound");
        dev("0000:02:00.0", "10de", "1b80", "030000");
        assert_eq!(supported_card(&d, list, false), None, "an older card");
        dev("0000:01:00.0", "10de", "2f04", "030000");
        assert_eq!(supported_card(&d, list, false).unwrap(), "NVIDIA GeForce RTX 5070");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_a_layer_for_this_kernel_is_taken() {
        assert_eq!(version_for("nvidia-620.73.04-7.3.11.sqfs", "7.3.11").as_deref(), Some(V));
        assert_eq!(version_for("nvidia-620.73.04-7.3.11.sqfs", "7.3.12"), None);
        assert_eq!(version_for("nvidia-620.73.04-7.3.11.sqfs", "3.11"), None);
        assert_eq!(version_for("mesa-1-7.3.11.sqfs", "7.3.11"), None);
    }

    #[test]
    fn what_is_kept_reads_back_from_its_copy_too() {
        let f = std::env::temp_dir().join(format!("hearth-gpu-kept-{}", std::process::id()));
        let k = Kept { version: V.into(), trying: true, failed: 1, open: false, why: "x".into() };
        k.write(&f).unwrap();
        assert_eq!(Kept::read(&f), k);
        std::fs::write(&f, "{half").unwrap();
        assert_eq!(Kept::read(&f), k, "the copy");
        std::fs::write(f.with_extension("bak"), "").unwrap();
        assert_eq!(Kept::read(&f), Kept::default());
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_file(f.with_extension("bak"));
    }
}
