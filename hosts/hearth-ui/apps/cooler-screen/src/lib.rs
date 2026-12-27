//! Hearth Cooler Screen: what a cooler's own little screen shows (the approved boards docs/mockups/cooler-screen).
//!
//! * [`conf`]: the person's choices (~/.config/nimbus/cooler-screen.json, merged and atomic with a .bak: red flag 9);
//! * [`data`]: what the faces show, read live (CPU and graphics card heat and use, the cooler's coolant, fans and pump
//!   when the PC reports them, the game running and its frames a second, the song, the weather, Ithil);
//! * [`face`]: the six faces drawn into one 640 x 480 picture (the cooler's screen, the app's preview, CI's pictures);
//! * [`room`]: Ithil's room on her face, in her two looks and two styles, and what she's doing there;
//! * [`warn`]: when something is too hot or the pump stopped;
//! * [`screen`]: finding the cooler's screen and keeping it on, apart from the desktop's screens;
//! * [`show`]: `--show`, the user service that puts the picture on the cooler's screen once a second.

pub mod conf;
pub mod data;
pub mod face;
pub mod live;
pub mod room;
pub mod screen;
pub mod show;
pub mod warn;

pub const APP: &str = "cooler-screen";
/// The cooler's screen (the Nautilus II's): what the faces are drawn at.
pub const W: u32 = 640;
pub const H: u32 = 480;

/// °C → what the person reads (°F unless they picked °C).
pub fn temp_in(c: f64, unit_f: bool) -> f64 {
    if unit_f {
        c * 9.0 / 5.0 + 32.0
    } else {
        c
    }
}

/// "1,150" (whole numbers with commas).
pub fn commas(n: f64) -> String {
    let n = n.round().max(0.0) as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// "1 hr 12 min", "8 min".
pub fn played(secs: u64) -> String {
    let m = secs / 60;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_and_units() {
        assert_eq!(temp_in(100.0, true).round(), 212.0);
        assert_eq!(temp_in(42.0, true).round(), 108.0, "the board's CPU 108°F");
        assert_eq!(temp_in(30.0, false), 30.0);
        assert_eq!(commas(1150.0), "1,150");
        assert_eq!(commas(980.0), "980");
        assert_eq!(commas(1234567.0), "1,234,567");
        assert_eq!(played(72 * 60), "1 hr 12 min");
        assert_eq!(played(8 * 60 + 30), "8 min");
        assert_eq!(played(120 * 60), "2 hr");
    }
}
