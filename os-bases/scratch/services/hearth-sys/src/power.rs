//! Power modes (Battery saver, Balanced, Performance): power-profiles-daemon's two bus names. What it turns:
//!   platform_profile    the PC maker's own switch (fans, power limits), where the kernel has one
//!   energy_performance_preference   the processor's (AMD's and Intel's P-state drivers)
//! Whatever is there is used, both when both are. A PC with neither has only Balanced, so nothing is offered that
//! would do nothing. The mode is kept (power-mode); a program can hold another one while it runs.

use crate::{auth, store};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{fdo, interface, Connection};

pub const MODES: [&str; 3] = ["power-saver", "balanced", "performance"];

/// The firmware's word for a mode, the first of these it has.
fn platform_words(mode: &str) -> &'static [&'static str] {
    match mode {
        "power-saver" => &["low-power", "quiet", "cool"],
        "performance" => &["performance", "balanced-performance"],
        _ => &["balanced", "custom"],
    }
}

fn epp_word(mode: &str) -> &'static str {
    match mode {
        "power-saver" => "power",
        "performance" => "performance",
        _ => "balance_performance",
    }
}

pub struct Switches {
    platform: Option<(PathBuf, Vec<String>)>,
    epp: Vec<PathBuf>,
}

impl Switches {
    pub fn find() -> Switches {
        let p = store::at("/sys/firmware/acpi/platform_profile");
        let choices: Vec<String> = store::read(&store::at("/sys/firmware/acpi/platform_profile_choices")).split_whitespace().map(str::to_string).collect();
        let platform = (p.exists() && ["power-saver", "performance"].iter().any(|m| platform_words(m).iter().any(|w| choices.iter().any(|c| c == w)))).then_some((p, choices));
        let mut epp: Vec<PathBuf> = std::fs::read_dir(store::at("/sys/devices/system/cpu/cpufreq"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("energy_performance_preference"))
            .filter(|p| p.exists())
            .collect();
        epp.sort();
        Switches { platform, epp }
    }

    pub fn modes(&self) -> Vec<&'static str> {
        MODES
            .into_iter()
            .filter(|m| *m == "balanced" || !self.epp.is_empty() || self.platform.as_ref().is_some_and(|(_, c)| platform_words(m).iter().any(|w| c.iter().any(|x| x == w))))
            .collect()
    }

    pub fn driver(&self) -> &'static str {
        match (&self.platform, self.epp.is_empty()) {
            (Some(_), false) => "multiple",
            (Some(_), true) => "platform_profile",
            (None, false) => "cpufreq",
            _ => "placeholder",
        }
    }

    pub fn apply(&self, mode: &str) -> Result<(), String> {
        let mut wrong = Vec::new();
        let mut put = |p: &PathBuf, v: &str| {
            if let Err(e) = std::fs::write(p, v) {
                wrong.push(format!("{}: {e}", p.display()));
            }
        };
        if let Some((p, choices)) = &self.platform {
            if let Some(w) = platform_words(mode).iter().find(|w| choices.iter().any(|c| c == *w)) {
                put(p, w);
            }
        }
        for p in &self.epp {
            // The P-state drivers take a preference only with the "powersave" governor (their name for "you decide").
            let gov = p.with_file_name("scaling_governor");
            if store::read(&gov) != "powersave" && store::read(&p.with_file_name("scaling_available_governors")).split_whitespace().any(|g| g == "powersave") {
                put(&gov, "powersave");
            }
            put(p, epp_word(mode));
        }
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("; ")) }
    }
}

#[derive(Clone)]
struct Hold {
    cookie: u32,
    mode: String,
    reason: String,
    app: String,
    who: String,
}

#[derive(Default)]
pub struct State {
    holds: Vec<Hold>,
    last: u32,
}

/// Both bus names show the same thing.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<State>>);

fn chosen() -> String {
    let good = |t: &str| MODES.contains(&t.trim());
    let m = store::read_checked(&store::file("power-mode"), good).ok().flatten().map(|t| t.trim().to_string()).unwrap_or_else(|| "balanced".into());
    if Switches::find().modes().contains(&m.as_str()) { m } else { "balanced".into() }
}

pub fn at_start() -> Result<(), String> {
    let s = Switches::find();
    if s.modes().len() > 1 { s.apply(&chosen()) } else { Ok(()) }
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// What's in use: a hold on Battery saver wins, then one on Performance, then what the person chose.
    fn active(&self) -> String {
        let s = self.lock();
        ["power-saver", "performance"].iter().find(|m| s.holds.iter().any(|h| h.mode == **m)).map(|m| m.to_string()).unwrap_or_else(chosen)
    }
    fn set(&self, mode: &str) -> Result<(), String> {
        let sw = Switches::find();
        if !sw.modes().contains(&mode) {
            return Err(format!("this PC has no '{mode}' mode"));
        }
        sw.apply(mode)?;
        // Choosing one yourself ends what programs held.
        self.lock().holds.clear();
        store::write(&store::file("power-mode"), &format!("{mode}\n"))
    }
    fn hold(&self, mode: String, reason: String, app: String, who: String) -> Result<u32, String> {
        if mode != "power-saver" && mode != "performance" {
            return Err("only power-saver or performance can be held".into());
        }
        let sw = Switches::find();
        if !sw.modes().contains(&mode.as_str()) {
            return Err(format!("this PC has no '{mode}' mode"));
        }
        let cookie = {
            let mut s = self.lock();
            if s.holds.len() >= 64 {
                return Err("too many programs hold a power mode".into());
            }
            s.last = s.last.wrapping_add(1).max(1);
            let cookie = s.last;
            s.holds.push(Hold { cookie, mode, reason, app, who });
            cookie
        };
        sw.apply(&self.active())?;
        Ok(cookie)
    }
    fn release(&self, keep: impl Fn(&Hold) -> bool) -> Result<bool, String> {
        let gone = {
            let mut s = self.lock();
            let n = s.holds.len();
            s.holds.retain(|h| keep(h));
            n != s.holds.len()
        };
        if gone {
            Switches::find().apply(&self.active())?;
        }
        Ok(gone)
    }
    fn profiles(&self) -> Vec<HashMap<String, OwnedValue>> {
        let sw = Switches::find();
        sw.modes().into_iter().map(|m| dict(&[("Profile", m), ("Driver", sw.driver()), ("CpuDriver", sw.driver())])).collect()
    }
    fn holds(&self) -> Vec<HashMap<String, OwnedValue>> {
        self.lock().holds.iter().map(|h| dict(&[("Profile", &h.mode), ("Reason", &h.reason), ("ApplicationId", &h.app)])).collect()
    }
}

fn dict(pairs: &[(&str, &str)]) -> HashMap<String, OwnedValue> {
    pairs.iter().filter_map(|(k, v)| Some((k.to_string(), Value::from(v.to_string()).try_to_owned().ok()?))).collect()
}

macro_rules! profiles {
    ($ty:ident, $name:tt) => {
        pub struct $ty(pub Shared);

        #[interface(name = $name)]
        impl $ty {
            #[zbus(property)]
            fn active_profile(&self) -> String {
                self.0.active()
            }
            #[zbus(property)]
            async fn set_active_profile(&self, mode: String, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Option<Header<'_>>) -> zbus::Result<()> {
                let hdr = hdr.ok_or_else(|| fdo::Error::AccessDenied("nobody asked".into()))?;
                auth::check(conn, &hdr, "org.freedesktop.UPower.PowerProfiles.switch-profile", false, true).await?;
                self.0.set(&mode).map_err(|e| zbus::Error::from(fdo::Error::InvalidArgs(e)))
            }
            #[zbus(property)]
            fn performance_inhibited(&self) -> &str {
                ""
            }
            #[zbus(property)]
            fn performance_degraded(&self) -> &str {
                if store::read(std::path::Path::new("/sys/devices/system/cpu/intel_pstate/no_turbo")) == "1" { "high-operating-temperature" } else { "" }
            }
            #[zbus(property)]
            fn profiles(&self) -> Vec<HashMap<String, OwnedValue>> {
                self.0.profiles()
            }
            #[zbus(property)]
            fn actions(&self) -> Vec<String> {
                Vec::new()
            }
            #[zbus(property)]
            fn active_profile_holds(&self) -> Vec<HashMap<String, OwnedValue>> {
                self.0.holds()
            }
            #[zbus(property)]
            fn version(&self) -> &str {
                "hearth"
            }

            async fn hold_profile(&self, profile: String, reason: String, application_id: String, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<u32> {
                auth::check(conn, &hdr, "org.freedesktop.UPower.PowerProfiles.hold-profile", false, true).await?;
                let who = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
                let c = self.0.hold(profile, reason, application_id, who).map_err(fdo::Error::InvalidArgs)?;
                let _ = self.active_profile_changed(&em).await;
                Ok(c)
            }

            async fn release_profile(&self, cookie: u32, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
                let who = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
                match self.0.release(|h| !(h.cookie == cookie && h.who == who)) {
                    Ok(true) => {
                        let _ = Self::profile_released(&em, cookie).await;
                        let _ = self.active_profile_changed(&em).await;
                        Ok(())
                    }
                    Ok(false) => Err(fdo::Error::InvalidArgs("you hold no power mode by that number".into())),
                    Err(e) => Err(fdo::Error::Failed(e)),
                }
            }

            #[zbus(signal)]
            async fn profile_released(em: &SignalEmitter<'_>, cookie: u32) -> zbus::Result<()>;
        }
    };
}
profiles!(UPowerProfiles, "org.freedesktop.UPower.PowerProfiles");
profiles!(HadessProfiles, "net.hadess.PowerProfiles");

/// A program that held a mode and ended lets go of it.
pub fn watch_holders(conn: &zbus::blocking::Connection, shared: Shared) {
    let conn = conn.clone();
    std::thread::spawn(move || {
        let Ok(bus) = zbus::blocking::fdo::DBusProxy::new(&conn) else { return };
        let Ok(changes) = bus.receive_name_owner_changed() else { return };
        for c in changes {
            let Ok(a) = c.args() else { continue };
            if a.new_owner().is_none() {
                let gone = a.name().to_string();
                if let Err(e) = shared.release(|h| h.who != gone) {
                    eprintln!("power mode: {e}");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(platform: Option<&str>, epp: bool) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-sys-power-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        if let Some(c) = platform {
            std::fs::create_dir_all(d.join("sys/firmware/acpi")).unwrap();
            std::fs::write(d.join("sys/firmware/acpi/platform_profile"), "balanced\n").unwrap();
            std::fs::write(d.join("sys/firmware/acpi/platform_profile_choices"), c).unwrap();
        }
        if epp {
            let p = d.join("sys/devices/system/cpu/cpufreq/policy0");
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("energy_performance_preference"), "balance_performance").unwrap();
            std::fs::write(p.join("scaling_governor"), "performance").unwrap();
            std::fs::write(p.join("scaling_available_governors"), "performance powersave").unwrap();
        }
        d
    }

    #[test]
    fn each_pc_offers_what_it_can_do() {
        // One test, since the stand-in for / is the whole program's.
        let d = pc(None, false);
        std::env::set_var("HEARTH_SYS_ROOT", &d);
        assert_eq!(Switches::find().modes(), ["balanced"], "nothing to turn: only Balanced");
        let d2 = pc(Some("quiet balanced performance"), false);
        std::env::set_var("HEARTH_SYS_ROOT", &d2);
        let s = Switches::find();
        assert_eq!(s.modes(), MODES);
        s.apply("power-saver").unwrap();
        assert_eq!(std::fs::read_to_string(d2.join("sys/firmware/acpi/platform_profile")).unwrap(), "quiet");
        let d3 = pc(None, true);
        std::env::set_var("HEARTH_SYS_ROOT", &d3);
        let s = Switches::find();
        assert_eq!((s.modes().len(), s.driver()), (3, "cpufreq"));
        s.apply("performance").unwrap();
        let p = d3.join("sys/devices/system/cpu/cpufreq/policy0");
        assert_eq!(std::fs::read_to_string(p.join("energy_performance_preference")).unwrap(), "performance");
        assert_eq!(std::fs::read_to_string(p.join("scaling_governor")).unwrap(), "powersave");
        // Kept, and one that isn't a mode isn't used.
        let sh = Shared::default();
        sh.set("performance").unwrap();
        assert_eq!(sh.active(), "performance");
        let c = sh.hold("power-saver".into(), "test".into(), "app".into(), ":1.5".into()).unwrap();
        assert_eq!(sh.active(), "power-saver");
        assert!(sh.release(|h| h.cookie != c).unwrap());
        assert_eq!(sh.active(), "performance");
        assert!(sh.set("turbo").is_err());
        std::env::remove_var("HEARTH_SYS_ROOT");
        std::fs::remove_dir_all(d3).unwrap();
    }
}
