//! How much of the PC's memory the graphics may use (AMD). The kernel fixes the graphics' own total when their driver is loaded
//! (amdgpu_ttm_init takes ttm's pages_limit then; changing that one later doesn't change what games are told), so it counts from the next
//! start. hearth-init hands it to the driver (../../init/src/graphics_memory.rs): nothing on the start line, nothing in the start menu, and a
//! start with it that doesn't get to the screen is followed by one without.

use crate::graphics::{memory, Gpu, GB};
use crate::{kept, R};
use serde_json::{json, Value};
use std::path::Path;

pub const FILE: &str = "/data/system/graphics-memory.json";
const NOW: &str = "/run/brackhorn/graphics-memory.json";

/// The processor always keeps this much (MemTotal has the firmware's part taken off already, so that doesn't count twice).
fn keeps(total: u64) -> u64 {
    if total <= 8 * GB { 5 * GB } else { 4 * GB }
}

/// (the least, the most, what Linux gives by itself) in GB.
pub fn range(total: u64) -> (u64, u64, f64) {
    (2, total.saturating_sub(keeps(total)) / GB, (total / 2) as f64 / GB as f64)
}

fn can(g: &[Gpu]) -> Result<&Gpu, String> {
    if let Some(x) = g.iter().find(|x| x.maker == "amd" && !x.built_in).or_else(|| g.iter().find(|x| x.maker == "amd")) {
        let (lo, hi, _) = range(memory().0);
        return if hi < lo { Err("This PC has too little memory to give the graphics more and keep enough for the processor.".into()) } else { Ok(x) };
    }
    Err(match (g.iter().any(|x| x.maker == "nvidia"), g.iter().any(|x| x.maker == "intel")) {
        (true, _) => "Nvidia's driver decides itself how much of the PC's memory a game may use.",
        (_, true) => "Intel's graphics may already use what they need: there's no limit to raise.",
        _ => "Nothing here says how much memory its graphics may use.",
    }
    .into())
}

pub fn set(gb: &str) -> R {
    let g = crate::graphics::all();
    if kept::test().is_none() {
        can(&g)?;
    }
    let (lo, hi, _) = range(memory().0);
    let n = gb.parse::<u64>().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("The graphics may use {lo} to {hi} GB here: the processor always keeps the rest."))?;
    if Path::new("/run/hearth/from-stick").exists() {
        return Err("Brackhorn runs from the USB stick: this is for a PC it's installed on.".into());
    }
    kept::read(Path::new(FILE))?;
    kept::write(Path::new(FILE), &json!({"gb": n, "state": "new"}))?;
    kept::happened(&format!("The graphics may use {n} GB from the next start"), "If that start doesn't get to the screen, the one after it uses the old setting by itself.", "info");
    Ok(json!({"ok": true, "restart": true}))
}

pub fn off() -> R {
    kept::read(Path::new(FILE))?;
    kept::write(Path::new(FILE), &json!({"gb": 0, "state": "off"}))?;
    kept::happened("The graphics limit is Linux's own again", "From the next start.", "info");
    Ok(json!({"ok": true, "restart": true}))
}

pub fn status(g: &[Gpu]) -> Value {
    let (lo, hi, own) = range(memory().0);
    let (x, why) = match can(g) {
        Ok(x) => (Some(x), String::new()),
        Err(e) => (None, e),
    };
    let v = kept::read(Path::new(FILE)).unwrap_or_default();
    let now = kept::read(Path::new(NOW)).unwrap_or_default();
    let trial = match v["state"].as_str() {
        Some("new") => "waiting",
        Some("trying") => "trying",
        Some("failed") => "failed",
        _ => "",
    };
    json!({"supported": x.is_some(), "why": why, "kind": x.map(|x| if x.built_in { "apu" } else { "card" }), "lo": lo, "hi": hi, "linux": own,
        "bios": x.filter(|x| x.built_in).map_or(0, |x| x.own), "gttNow": x.map_or(0, |x| x.may), "gb": v["gb"].as_u64().unwrap_or(0), "nowGb": now["gb"].as_u64().unwrap_or(0),
        "trial": trial, "failed": (trial == "failed").then(|| json!({"gb": v["failed"], "at": v["at"]})), "before": false})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_the_graphics_may_have() {
        // An Ally with 16 GB, 4 of them the firmware's: what's left is 11.5 or so
        let (lo, hi, own) = range(23 * GB / 2);
        assert_eq!((lo, hi), (2, 7));
        assert!(own < 6.0);
        assert!(range(7 * GB + GB / 2).1 == 2, "8 GB of memory: 5 stay the processor's");
        assert!(range(6 * GB).1 < 2);
    }
}
