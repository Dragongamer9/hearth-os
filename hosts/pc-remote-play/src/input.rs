//! The controller as the PC gets it: every button, both sticks and both triggers, in Moonlight's own form (the PC's
//! Sunshine makes it a controller there). And the quick menu's hold: Guide held for a second (board 4 and g3), or
//! View + Menu together on a controller without a Guide button.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pad {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub view: bool,
    pub menu: bool,
    pub nexus: bool,
    pub ls: bool,
    pub rs: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// -1..1, up is negative (as evdev gives it).
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    /// 0..1.
    pub lt: f32,
    pub rt: f32,
}

/// Moonlight's controller event: (buttons, left trigger, right trigger, lx, ly, rx, ry). Sticks up are positive Y
/// there (XInput), so evdev's Y is turned over.
pub fn moonlight(p: &Pad) -> (u32, u8, u8, i16, i16, i16, i16) {
    // moonlight-common-c's flags (Limelight.h), the same values as moonlight_common::stream::control::ControllerButtons.
    const A: u32 = 0x1000;
    const B: u32 = 0x2000;
    const X: u32 = 0x4000;
    const Y: u32 = 0x8000;
    const UP: u32 = 0x0001;
    const DOWN: u32 = 0x0002;
    const LEFT: u32 = 0x0004;
    const RIGHT: u32 = 0x0008;
    const PLAY: u32 = 0x0010;
    const BACK: u32 = 0x0020;
    const LS: u32 = 0x0040;
    const RS: u32 = 0x0080;
    const LB: u32 = 0x0100;
    const RB: u32 = 0x0200;
    const SPECIAL: u32 = 0x0400;
    let mut b = 0u32;
    for (on, f) in [
        (p.a, A), (p.b, B), (p.x, X), (p.y, Y), (p.up, UP), (p.down, DOWN), (p.left, LEFT), (p.right, RIGHT),
        (p.menu, PLAY), (p.view, BACK), (p.ls, LS), (p.rs, RS), (p.lb, LB), (p.rb, RB), (p.nexus, SPECIAL),
    ] {
        if on { b |= f; }
    }
    let ax = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    let tr = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (b, tr(p.lt), tr(p.rt), ax(p.lx), ax(-p.ly), ax(p.rx), ax(-p.ry))
}

/// The quick menu's hold: Guide (or View + Menu) for a second.
#[derive(Debug, Default)]
pub struct Combo {
    since: Option<u64>,
    fired: bool,
}

pub const HOLD_MS: u64 = 1000;

impl Combo {
    /// Fed every change (and the reader's one-second check while held): true once, when it's been held 1 s.
    pub fn feed(&mut self, p: &Pad, now_ms: u64) -> bool {
        if p.nexus || (p.view && p.menu) {
            let s = *self.since.get_or_insert(now_ms);
            if !self.fired && now_ms.saturating_sub(s) >= HOLD_MS {
                self.fired = true;
                return true;
            }
        } else {
            self.since = None;
            self.fired = false;
        }
        false
    }
    pub fn holding(&self) -> bool {
        self.since.is_some() && !self.fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pc_gets_the_controller() {
        let p = Pad { a: true, menu: true, rb: true, lx: 1.0, ly: -1.0, rt: 1.0, nexus: true, ..Pad::default() };
        let (b, lt, rt, lx, ly, rx, ry) = moonlight(&p);
        assert_eq!(b, 0x1000 | 0x0010 | 0x0200 | 0x0400);
        assert_eq!((lt, rt), (0, 255));
        assert_eq!((lx, ly, rx, ry), (32767, 32767, 0, 0), "stick up is +Y for the PC");
    }

    #[test]
    fn hold_guide_for_the_menu() {
        let mut c = Combo::default();
        let g = Pad { nexus: true, ..Pad::default() };
        assert!(!c.feed(&g, 100));
        assert!(c.holding());
        assert!(c.feed(&g, 1100));
        assert!(!c.feed(&g, 2500));
        assert!(!c.feed(&Pad::default(), 2600));
        let both = Pad { view: true, menu: true, ..Pad::default() };
        assert!(!c.feed(&both, 3000));
        assert!(c.feed(&both, 4000));
    }
}
