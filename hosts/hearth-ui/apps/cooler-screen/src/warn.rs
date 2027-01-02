//! Warnings (board 5): when the CPU, the graphics card or the coolant passes the person's limit, the screen switches
//! to Temperatures with an orange line saying what's hot, and (when they asked) a notification on the desktop says
//! what's hot and which program is using the most. It counts as cool again 3 °C (about 5 °F) under the limit, so it
//! doesn't flicker. The pump stopping is always shown and always told on the desktop: it can't be turned off. A pump
//! the PC doesn't report is never called stopped (red flag 18).

use crate::conf::Conf;
use crate::data::Data;

/// How far under the limit it counts as cool again (°C).
pub const COOL_BY: f64 = 3.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Hot {
    /// "CPU is hot · 194°F"
    Part(&'static str, f64),
    PumpStopped,
}

impl Hot {
    pub fn words(&self, unit_f: bool) -> String {
        match self {
            Hot::Part(n, c) => format!("{n} is hot · {:.0}°{}", crate::temp_in(*c, unit_f), if unit_f { "F" } else { "C" }),
            Hot::PumpStopped => "The pump stopped".to_string(),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Watch {
    /// what's hot now (kept until it cools by COOL_BY)
    hot: Vec<&'static str>,
    /// the pump read 0 this many times in a row (once a second): stopped after 5
    pump_zero: u32,
    /// told on the desktop already (once each time it gets hot)
    told: Vec<&'static str>,
}

impl Watch {
    /// What's hot now, worst first. Also returns what to tell on the desktop now (each once until it's cool again).
    pub fn check(&mut self, c: &Conf, d: &Data) -> (Option<Hot>, Vec<Hot>) {
        let mut out: Vec<Hot> = Vec::new();
        let mut tell: Vec<Hot> = Vec::new();
        // the pump: always
        match d.pump {
            Some(r) if r < 1.0 => self.pump_zero += 1,
            _ => self.pump_zero = 0,
        }
        if self.pump_zero >= 5 {
            out.push(Hot::PumpStopped);
            if !self.told.contains(&"pump") {
                self.told.push("pump");
                tell.push(Hot::PumpStopped);
            }
        } else {
            self.told.retain(|x| *x != "pump");
        }
        let parts: [(&'static str, Option<f64>, f64); 3] = [("CPU", d.cpu_t, c.cpu_hot), ("GPU", d.gpu_t, c.gpu_hot), ("Coolant", d.coolant_t, c.coolant_hot)];
        for (name, v, limit) in parts {
            let was = self.hot.contains(&name);
            let now = match v {
                Some(t) if c.warn => t >= limit || (was && t > limit - COOL_BY),
                _ => false,
            };
            if now {
                if !was {
                    self.hot.push(name);
                }
                let t = v.unwrap_or(limit);
                out.push(Hot::Part(name, t));
                if c.notify && !self.told.contains(&name) {
                    self.told.push(name);
                    tell.push(Hot::Part(name, t));
                }
            } else {
                self.hot.retain(|x| *x != name);
                self.told.retain(|x| *x != name);
            }
        }
        (out.into_iter().next(), tell)
    }
}

/// The program using the most CPU now (for the desktop's notification): its name, from /proc.
pub fn busiest() -> Option<String> {
    let o = hearth_g15::run_out(&["ps", "-eo", "comm,pcpu", "--sort=-pcpu", "--no-headers"], 2)?;
    let l = o.lines().next()?;
    let name = l.rsplitn(2, ' ').nth(1)?.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// Tells it on the desktop (a notification; the pump's is urgent).
pub fn tell(h: &Hot, unit_f: bool) {
    let (urgency, body) = match h {
        Hot::PumpStopped => ("critical", "Your cooler's pump isn't turning. Save your work and turn the PC off before it overheats.".to_string()),
        Hot::Part(..) => ("normal", match busiest() { Some(p) => format!("{p} is using the most right now."), None => String::new() }),
    };
    let _ = std::process::Command::new("notify-send").args(["-a", &*hearth_ui::words::word("Hearth Cooler Screen"), "-u", urgency, &h.words(unit_f), &body]).spawn().map(hearth_ui::run::reap);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(cpu: f64, pump: Option<f64>) -> Data {
        Data { cpu_t: Some(cpu), gpu_t: Some(50.0), pump, ..Data::default() }
    }

    #[test]
    fn hot_then_cool_again_without_flicker() {
        let c = Conf::default();
        let mut w = Watch::default();
        assert_eq!(w.check(&c, &data(60.0, Some(2400.0))).0, None);
        let (h, tell) = w.check(&c, &data(90.0, Some(2400.0)));
        assert_eq!(h, Some(Hot::Part("CPU", 90.0)));
        assert_eq!(tell.len(), 1, "told once");
        assert_eq!(h.unwrap().words(true), "CPU is hot · 194°F", "board 5's line");
        let (h, tell) = w.check(&c, &data(83.0, Some(2400.0)));
        assert!(h.is_some() && tell.is_empty(), "still hot until 3 °C under, and not told again");
        assert_eq!(w.check(&c, &data(81.0, Some(2400.0))).0, None);
        let (_, tell) = w.check(&c, &data(86.0, Some(2400.0)));
        assert_eq!(tell.len(), 1, "told again the next time");
    }

    #[test]
    fn warnings_off_but_the_pump_always() {
        let mut c = Conf::default();
        c.warn = false;
        let mut w = Watch::default();
        assert_eq!(w.check(&c, &data(99.0, Some(2400.0))).0, None);
        for _ in 0..4 {
            assert_eq!(w.check(&c, &data(50.0, Some(0.0))).0, None, "a moment's 0 isn't stopped");
        }
        let (h, tell) = w.check(&c, &data(50.0, Some(0.0)));
        assert_eq!(h, Some(Hot::PumpStopped));
        assert_eq!(tell, vec![Hot::PumpStopped]);
        let mut w = Watch::default();
        for _ in 0..10 {
            assert_eq!(w.check(&c, &data(50.0, None)).0, None, "a pump the PC doesn't report is never called stopped");
        }
    }
}
