//! Hearth Link's side of Hearth Memory (hosts/hearth-link/src/memlend.rs): your own devices keeping this one's caches
//! and lending memory for them. Asked in the background at most every 30 seconds (its link test can take a while), so
//! the window never waits for the network; the page shows the newest answer, or says Hearth Link didn't answer.

use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn ask(cmd: &str) -> Value {
    // comparing Ithil's model loads it on both devices: that can take minutes
    let secs = if cmd == "memory.ai.compare" { "900" } else { "60" };
    let mut c = vec!["timeout".to_string(), secs.into()];
    c.extend(hearth_ui::run::link_call(cmd, &json!({})));
    let o = hearth_ui::run::blocking_here(&c);
    o.json().filter(Value::is_object).unwrap_or(Value::Null)
}

/// The newest memory.status (Null until Hearth Link has answered once, or when it isn't running).
pub fn status() -> Value {
    if std::env::var_os("HEARTH_MEMORY_FIXTURE").is_some() {
        return Value::Null;
    }
    let (fresh, v) = match &*LAST.lock().unwrap_or_else(|e| e.into_inner()) {
        Some((t, v)) => (t.elapsed() < Duration::from_secs(30), v.clone()),
        None => (false, Value::Null),
    };
    if !fresh && !ASKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let _ = std::thread::Builder::new().name("memory-link".into()).spawn(|| {
            let v = ask("memory.status");
            *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), v));
            ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
    v
}

/// One of Hearth Link's memory commands now (memory.send.now, memory.back).
pub fn call(cmd: &str) -> Result<(), String> {
    let v = ask(cmd);
    if v["ok"] == true {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    } else {
        Err(v["error"].as_str().unwrap_or("Hearth Link didn't answer (is it running?)").to_string())
    }
}

/// Ithil's line in "Send the heavy work instead", from Hearth Link's memory.status "ai": (line, tag, can't be reached).
pub fn ithil_row(ai: &Value, to: &str) -> (String, String, bool) {
    let r = &ai["routes"];
    let c = &ai["compare"];
    let secs = |v: &Value| v.as_f64().map(|s| if s >= 60.0 { format!("{:.0} min", s / 60.0) } else { format!("{s:.0} s") });
    let times = match (secs(&c["hereS"]), secs(&c["thereS"])) {
        (Some(h), Some(t)) => format!(" · {t} there, it would take {h} here"),
        (None, Some(t)) => format!(" · {t} there (no model of hers here)"),
        _ => String::new(),
    };
    let why = r["why"].as_str().unwrap_or("");
    if r["last"] == "here" {
        return (format!("{to} couldn't be reached ({why}): her answers come from this device until it's back"), "HERE".into(), true);
    }
    if !why.is_empty() && r["last"] != "there" {
        return (format!("she can't be reached on {to} ({why})"), "OFF".into(), true);
    }
    if ai["using"] != true {
        return (format!("her model goes to {to} once Hearth Link is running here"), "WAITING".into(), true);
    }
    (format!("her model runs on {to}; this device keeps the conversation{times}"), "SENT".into(), false)
}

/// MB/s from Hearth Link's megabits.
pub fn mbs(mbit: f64) -> f64 {
    mbit / 8.0
}

/// What the link is faster and slower than (the boards' "How fast each way is" figures, MB/s).
pub fn compare(mb_s: f64) -> (String, String) {
    const WAYS: &[(&str, f64)] = &[("Wi-Fi", 100.0), ("a microSD card", 100.0), ("2.5 Gb Ethernet", 290.0), ("the device's own SSD", 3000.0), ("RAM", 60000.0)];
    let faster: Vec<&str> = WAYS.iter().filter(|w| mb_s > w.1).map(|w| w.0).collect();
    let slower: Vec<&str> = WAYS.iter().filter(|w| mb_s <= w.1).map(|w| w.0).collect();
    (if faster.is_empty() { "nothing here".into() } else { faster.join(", ") }, slower.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ithils_line() {
        let ai = json!({"using": true, "routes": {"last": "there", "why": ""}, "compare": {"hereS": 540.0, "thereS": 41.0}});
        let (l, t, down) = ithil_row(&ai, "chris-hearth");
        assert_eq!(t, "SENT");
        assert!(!down && l.contains("41 s there, it would take 9 min here"));
        let ai = json!({"using": true, "routes": {"last": "here", "why": "it's off"}, "compare": {}});
        assert_eq!(ithil_row(&ai, "chris-hearth").1, "HERE");
        let ai = json!({"using": true, "routes": {"last": "", "why": "it's off"}, "compare": {}});
        let (l, t, down) = ithil_row(&ai, "chris-hearth");
        assert!(down && t == "OFF" && l.contains("can't be reached"));
    }

    #[test]
    fn link_compared() {
        let (f, s) = compare(142.0);
        assert!(f.contains("microSD") && s.contains("SSD") && s.contains("RAM"));
        assert_eq!(mbs(800.0), 100.0);
    }
}
