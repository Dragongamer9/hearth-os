//! How much of the PC's memory the graphics may use, as somebody set it in the Memory app (../../memory/src/limit.rs). AMD's driver takes it
//! once, when it's loaded (ttm's pages_limit), so it's handed over here, right before the drivers are. Nothing is on the start line or in the
//! start menu, so every other system on this PC, the one before this too, starts as it always did.
//!
//! A new one is tried once: a start with it that doesn't get to the screen is followed by one without, and it's taken out. One that worked
//! before may miss two starts in a row (somebody can turn the PC off in the middle of one).

use std::path::Path;

use serde_json::{json, Value};

use crate::{etc, modules};

const KEPT: &str = "/data/system/graphics-memory.json";
const NOW: &str = "/run/brackhorn/graphics-memory.json";
const GB: u64 = 1 << 30;

/// What this start does with it: the state to write down first, and how much, or why not.
pub fn decide(state: &str, gb: u64, total: u64) -> (&'static str, Result<u64, &'static str>) {
    if gb == 0 {
        return ("off", Err(""));
    }
    // (memory was taken out of the PC since: nothing would be left for programs)
    if gb * GB + 3 * GB > total {
        return ("failed", Err("this PC has less memory than when it was set"));
    }
    match state {
        "new" => ("trying", Ok(gb)),
        "good" => ("once", Ok(gb)),
        "once" => ("twice", Ok(gb)),
        "trying" => ("failed", Err("the last start with it never got to the screen")),
        "twice" => ("failed", Err("the last two starts with it never got to the screen")),
        _ => ("failed", Err("")),
    }
}

fn read(f: &Path) -> Option<Value> {
    let one = |f: &Path| std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object);
    one(f)
}

fn write(v: &Value) -> std::io::Result<()> {
    etc::replace(Path::new(KEPT), &(v.to_string() + "\n"), 0o644)
}

/// Right before the drivers are loaded.
pub fn hand_over(ix: &mut modules::Index, say: &dyn Fn(&str)) {
    let Some(mut v) = read(Path::new(KEPT)) else { return };
    let gb = v["gb"].as_u64().unwrap_or(0);
    let was = v["state"].as_str().unwrap_or("").to_string();
    if gb == 0 || was == "failed" || !crate::crash::mounted("/data") {
        return;
    }
    if std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "hearth.safe=1") {
        say("graphics memory: Linux's own for this start (safe graphics was picked)");
        return;
    }
    let mem = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let total = mem.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    let (next, what) = decide(&was, gb, total);
    v["state"] = json!(next);
    if let Err(why) = what {
        (v["failed"], v["why"]) = (json!(gb), json!(why));
        v["at"] = json!(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    }
    // Written down before it's used: a start that hangs counts. When that can't be, it isn't used.
    if let Err(e) = write(&v) {
        say(&format!("graphics memory: Linux's own for this start: it couldn't be written down ({e})"));
        return;
    }
    match what {
        Ok(gb) => {
            let pages = gb * GB / 4096;
            ix.set("ttm", &format!("pages_limit={pages}"));
            if modules::loaded("ttm") {
                let _ = std::fs::write("/sys/module/ttm/parameters/pages_limit", pages.to_string());
            }
            let _ = std::fs::create_dir_all("/run/brackhorn");
            let _ = std::fs::write(NOW, json!({"gb": gb}).to_string());
            say(&format!("graphics memory: the graphics may use {gb} GB of the PC's memory in this start"));
        }
        Err(why) => crate::early::problem(say, &format!("GRAPHICS-MEMORY-WENT-BACK: {gb} GB for the graphics: {why}; Linux's own amount is used from now on")),
    }
}

/// Brackhorn is on the screen: what was being tried works.
pub fn came_up(say: &dyn Fn(&str)) {
    if !Path::new(NOW).exists() {
        return;
    }
    let Some(mut v) = read(Path::new(KEPT)) else { return };
    // (something new set in the meantime is for the next start)
    if ["trying", "once", "twice"].iter().any(|s| v["state"] == *s) {
        let first = v["state"] == "trying";
        v["state"] = json!("good");
        if write(&v).is_ok() && first {
            say(&format!("graphics memory: {} GB works: it stays", v["gb"]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_one_gets_one_try_and_a_good_one_two() {
        let all = 12 * GB;
        let (s, w) = decide("new", 7, all);
        assert!(w.is_ok());
        let (s, w) = decide(s, 7, all);
        assert!(w.is_err() && s == "failed");
        assert!(decide(s, 7, all).1.is_err(), "it stays out");
        let (s, w) = decide("good", 7, all);
        assert!(w.is_ok());
        let (s, w) = decide(s, 7, all);
        assert!(w.is_ok());
        assert_eq!(decide(s, 7, all).0, "failed");
        assert!(decide("good", 10, all).1.is_err(), "the processor keeps some");
        assert_eq!(decide("new", 0, all).0, "off");
    }
}
