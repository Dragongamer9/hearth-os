//! Touchscreens on Chromebooks. A Chromebook's firmware lists every touchscreen its model was ever made with (a BLOOGUARD:
//! Elan, Goodix and G2Touch), and all of them hang off the same power and reset pins. The kernel takes each for a part of
//! its own: when it looks for one that isn't there and gives up, it switches that one's power off, and with it the one that
//! is there, in the middle of being set up ("failed to reset device: -121"). The same after a sleep.
//!
//! So once the kernel is done looking, Hearth tries them one at a time and stops at the first that answers: nothing
//! switches the power off after that. Only on a Chromebook's own firmware, and only where several share a bus.

use std::path::{Path, PathBuf};

/// Is this PC's firmware a Chromebook's own? (Its maker can be anybody: "HP" on a BLOOGUARD.)
pub fn chromebook(root: &Path) -> bool {
    ["bios_version", "product_family"].iter().any(|f| std::fs::read_to_string(root.join("sys/class/dmi/id").join(f)).is_ok_and(|t| t.starts_with("Google_")))
}

/// Parts on one I2C bus that each have a power switch of their own in the firmware's tables, bus by bus.
fn groups(root: &Path) -> Vec<Vec<PathBuf>> {
    let mut by_bus: std::collections::BTreeMap<PathBuf, Vec<PathBuf>> = Default::default();
    for e in std::fs::read_dir(root.join("sys/bus/i2c/devices")).into_iter().flatten().flatten() {
        let Ok(real) = e.path().canonicalize() else { continue };
        // (a bus itself is listed here too: it has new_device)
        let switch = std::fs::read_dir(real.join("firmware_node/power_resources_D0")).is_ok_and(|mut d| d.next().is_some());
        if switch && !real.join("new_device").exists() {
            if let Some(bus) = real.parent() {
                by_bus.entry(bus.to_path_buf()).or_default().push(real.clone());
            }
        }
    }
    by_bus.into_values().map(|mut v| { v.sort(); v }).filter(|v| v.len() > 1).collect()
}

/// One bus: the one that has a driver is started again (its power may be gone); with none, each is tried until one answers.
/// Two with drivers are really two parts: left alone. `start` says whether the part answered.
fn one_answers(parts: &[(String, bool)], stop: &mut dyn FnMut(&str), start: &mut dyn FnMut(&str) -> bool) -> Option<String> {
    if parts.iter().filter(|p| p.1).count() > 1 {
        return None;
    }
    let mut order: Vec<&(String, bool)> = parts.iter().collect();
    order.sort_by_key(|p| !p.1);
    for (name, has_driver) in order {
        if *has_driver {
            stop(name);
        }
        if start(name) {
            return Some(name.clone());
        }
    }
    None
}

/// Waits until at most one of them has a driver (`most` times at most): while the kernel is still trying a part, it looks as if
/// it has one, and two being tried at once would pass for two real parts.
fn settled(most: u32, with_driver: &mut dyn FnMut() -> usize, pause: &mut dyn FnMut()) -> bool {
    for _ in 0..most {
        if with_driver() <= 1 {
            return true;
        }
        pause();
    }
    with_driver() <= 1
}

/// Every such bus, for real. What to say about each. `starting`: the kernel may still be trying them (at start, not after a sleep).
pub fn start_again(root: &Path, starting: bool) -> Vec<String> {
    if !chromebook(root) {
        return Vec::new();
    }
    let mut said = Vec::new();
    for g in groups(root) {
        let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        settled(if starting { 100 } else { 0 }, &mut || g.iter().filter(|p| p.join("driver").exists()).count(), &mut || std::thread::sleep(std::time::Duration::from_millis(100)));
        let parts: Vec<(String, bool)> = g.iter().map(|p| (name(p), p.join("driver").exists())).collect();
        let at = |n: &str| g.iter().find(|p| name(p) == n).cloned().unwrap_or_default();
        let mut stop = |n: &str| {
            let _ = std::fs::write(at(n).join("driver/unbind"), n);
        };
        // (the kernel answers after the driver has looked for the part, not before)
        let mut start = |n: &str| {
            let _ = std::fs::write(root.join("sys/bus/i2c/drivers_probe"), n);
            at(n).join("driver").exists()
        };
        let all = parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", ");
        said.push(match one_answers(&parts, &mut stop, &mut start) {
            Some(n) => format!("{n} answers (listed: {all})"),
            None => format!("none of {all} was started"),
        });
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, bios: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-touch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sys/class/dmi/id")).unwrap();
        std::fs::write(d.join("sys/class/dmi/id/bios_version"), bios).unwrap();
        std::fs::write(d.join("sys/class/dmi/id/product_family"), "\n").unwrap();
        std::fs::create_dir_all(d.join("sys/bus/i2c/devices")).unwrap();
        for (bus, part, switch) in [("i2c-7", "i2c-ELAN0001:00", true), ("i2c-7", "i2c-GTCH7503:00", true), ("i2c-6", "i2c-ELAN0000:00", true), ("i2c-5", "i2c-DLGS7219:00", false), ("i2c-5", "i2c-10EC5682:00", false)] {
            let real = d.join("sys/devices").join(bus).join(part);
            std::fs::create_dir_all(real.join("firmware_node")).unwrap();
            if switch {
                std::fs::create_dir_all(real.join("firmware_node/power_resources_D0/LNXPOWER:01")).unwrap();
            }
            std::fs::write(d.join("sys/devices").join(bus).join("new_device"), "").unwrap();
            std::os::unix::fs::symlink(&real, d.join("sys/bus/i2c/devices").join(part)).unwrap();
            let _ = std::os::unix::fs::symlink(d.join("sys/devices").join(bus), d.join("sys/bus/i2c/devices").join(bus));
        }
        d
    }

    #[test]
    fn only_parts_that_share_a_bus_and_have_a_power_switch() {
        let d = tree("groups", "Google_Bloog.11297.349.0\n");
        let g: Vec<Vec<String>> = groups(&d).iter().map(|g| g.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()).collect();
        assert_eq!(g, [["i2c-ELAN0001:00", "i2c-GTCH7503:00"]]);
        assert!(chromebook(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_is_touched_on_any_other_pc() {
        let d = tree("other", "F.42\n");
        assert!(!chromebook(&d));
        assert!(start_again(&d, true).is_empty());
        assert!(!d.join("sys/bus/i2c/drivers_probe").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    fn run(parts: &[(&str, bool)], there: &str) -> (Option<String>, Vec<String>) {
        let parts: Vec<(String, bool)> = parts.iter().map(|(n, b)| (n.to_string(), *b)).collect();
        let log = std::cell::RefCell::new(Vec::new());
        let r = one_answers(&parts, &mut |n| log.borrow_mut().push(format!("stop {n}")), &mut |n| {
            log.borrow_mut().push(format!("start {n}"));
            n == there
        });
        (r, log.into_inner())
    }

    #[test]
    fn two_still_being_tried_arent_two_parts() {
        let run = |most, mut left: usize| {
            let pauses = std::cell::Cell::new(0);
            let left = std::cell::RefCell::new(&mut left);
            let ok = settled(most, &mut || **left.borrow(), &mut || {
                pauses.set(pauses.get() + 1);
                if pauses.get() == 3 {
                    **left.borrow_mut() = 1;
                }
            });
            (ok, pauses.get())
        };
        assert_eq!(run(100, 2), (true, 3));
        assert_eq!(run(100, 1), (true, 0));
        assert_eq!(run(2, 2), (false, 2));
        assert_eq!(run(0, 2), (false, 0));
    }

    #[test]
    fn it_stops_at_the_one_that_answers() {
        // Nothing is tried after it: a try that fails switches the shared power off.
        let (r, log) = run(&[("elan", false), ("g2", false), ("goodix", false)], "g2");
        assert_eq!((r.as_deref(), log), (Some("g2"), vec!["start elan".to_string(), "start g2".into()]));
        // the one with a driver first, started again (after a sleep its power was switched off)
        let (r, log) = run(&[("elan", false), ("g2", true)], "g2");
        assert_eq!((r.as_deref(), log), (Some("g2"), vec!["stop g2".to_string(), "start g2".into()]));
        // two that work are two parts
        assert_eq!(run(&[("a", true), ("b", true)], "a"), (None, vec![]));
    }
}
