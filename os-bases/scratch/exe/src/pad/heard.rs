//! What the desktop says of keys and the mouse, kept in order for DirectInput: a game that looks only now and then still hears a quick press.

use std::{collections::VecDeque, sync::Mutex};

use crate::{k32, user::msg::Raw};

/// One thing that happened: a key by DirectInput's number, a button from 0, how far the mouse went (0 across, 1 down, 2 its wheel).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Key(u8, bool), Click(u8, bool), Move(u8, i32) }
struct Heard { all: VecDeque<(u32, What)>, first: u64, keys: [bool; 256], clicks: [bool; 5], spot: Option<(usize, i32, i32)>, told: bool }
static H: Mutex<Heard> = Mutex::new(Heard::new());
const MOST: usize = 2048;

/// A key's number in DirectInput, out of Linux' own: the first 88 are the same.
pub fn number(code: u32) -> Option<u8> {
    Some(match code {
        1..=83 | 86..=88 => code as u8,
        96 => 0x9c, 97 => 0x9d, 98 => 0xb5, 99 => 0xb7, 100 => 0xb8, 102 => 0xc7, 103 => 0xc8, 104 => 0xc9, 105 => 0xcb, 106 => 0xcd, 107 => 0xcf, 108 => 0xd0, 109 => 0xd1, 110 => 0xd2, 111 => 0xd3,
        113 => 0xa0, 114 => 0xae, 115 => 0xb0, 119 => 0xc5, 125 => 0xdb, 126 => 0xdc, 127 => 0xdd,
        _ => return None,
    })
}
impl Heard {
    const fn new() -> Heard { Heard { all: VecDeque::new(), first: 0, keys: [false; 256], clicks: [false; 5], spot: None, told: false } }
    fn add(&mut self, when: u32, w: What) { if self.all.len() == MOST { self.all.pop_front(); self.first += 1; } self.all.push_back((when, w)); }
    fn take(&mut self, h: usize, r: &Raw, when: u32) {
        match r {
            Raw::Key { code, down, .. } => if let Some(k) = number(*code) { if std::mem::replace(&mut self.keys[k as usize], *down) != *down { self.add(when, What::Key(k, *down)); } },
            Raw::Button(b, down) => if let Some(k) = b.checked_sub(0x110).filter(|k| *k < 5) { if std::mem::replace(&mut self.clicks[k as usize], *down) != *down { self.add(when, What::Click(k as u8, *down)); } },
            // (a desktop that says how far the mouse itself went is believed instead)
            Raw::Move(..) if self.told => {}
            Raw::Move(x, y) => { if let Some((_, a, b)) = self.spot.filter(|s| s.0 == h) { for (n, d) in [x - a, y - b].into_iter().enumerate() { if d != 0 { self.add(when, What::Move(n as u8, d)); } } } self.spot = Some((h, *x, *y)); }
            Raw::Wheel(by, false) => self.add(when, What::Move(2, *by)),
            Raw::Left => self.spot = None,
            // (another window has the keys now: none is held any more, as far as this one knows)
            Raw::Active(false) => for k in 0..256 { if std::mem::take(&mut self.keys[k]) { self.add(when, What::Key(k as u8, false)); } },
            _ => {}
        }
    }
    fn since(&self, n: u64) -> (Vec<(u32, What)>, u64) { (self.all.iter().skip(n.saturating_sub(self.first) as usize).copied().collect(), self.first + self.all.len() as u64) }
}

pub fn hear(h: usize, r: &Raw) { H.lock().unwrap().take(h, r, unsafe { k32::GetTickCount() }); }
/// How far the mouse itself went.
pub fn went(x: i32, y: i32) { let (mut h, t) = (H.lock().unwrap(), unsafe { k32::GetTickCount() }); h.told = true; for (n, d) in [x, y].into_iter().enumerate() { if d != 0 { h.add(t, What::Move(n as u8, d)); } } }
/// What came after the `n`th thing, and how many there have been.
pub fn since(n: u64) -> (Vec<(u32, What)>, u64) { H.lock().unwrap().since(n) }
pub fn key(k: u8) -> bool { H.lock().unwrap().keys[k as usize] }
pub fn click(k: u8) -> bool { H.lock().unwrap().clicks[k as usize] }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts;

    #[test]
    fn keys_have_microsofts_numbers() {
        for (code, n) in [(1, facts::DIK_ESCAPE), (2, facts::DIK_1), (11, facts::DIK_0), (16, facts::DIK_Q), (28, facts::DIK_RETURN), (29, facts::DIK_LCONTROL), (30, facts::DIK_A), (42, facts::DIK_LSHIFT), (44, facts::DIK_Z), (54, facts::DIK_RSHIFT), (55, facts::DIK_MULTIPLY), (57, facts::DIK_SPACE), (58, facts::DIK_CAPITAL), (59, facts::DIK_F1), (69, facts::DIK_NUMLOCK), (70, facts::DIK_SCROLL), (83, facts::DIK_DECIMAL), (86, facts::DIK_OEM_102), (88, facts::DIK_F12),
            (96, facts::DIK_NUMPADENTER), (97, facts::DIK_RCONTROL), (98, facts::DIK_DIVIDE), (99, facts::DIK_SYSRQ), (100, facts::DIK_RMENU), (102, facts::DIK_HOME), (103, facts::DIK_UP), (104, facts::DIK_PRIOR), (105, facts::DIK_LEFT), (106, facts::DIK_RIGHT), (107, facts::DIK_END), (108, facts::DIK_DOWN), (109, facts::DIK_NEXT), (110, facts::DIK_INSERT), (111, facts::DIK_DELETE),
            (113, facts::DIK_MUTE), (114, facts::DIK_VOLUMEDOWN), (115, facts::DIK_VOLUMEUP), (119, facts::DIK_PAUSE), (125, facts::DIK_LWIN), (126, facts::DIK_RWIN), (127, facts::DIK_APPS)] { assert_eq!(number(code), Some(n as u8), "{code}"); }
    }

    #[test]
    fn a_quick_press_is_heard() {
        let mut h = Heard::new();
        let k = |down, again| Raw::Key { code: 30, down, again, base: 0x61, text: String::new(), caps: false, num: false };
        for r in [Raw::Move(10, 10), Raw::Move(14, 7), k(true, false), k(true, true), k(false, false), Raw::Left, Raw::Move(90, 90), Raw::Button(0x111, true), k(true, false), Raw::Active(false)] { h.take(1, &r, 5); }
        assert_eq!(h.since(0).0.iter().map(|x| x.1).collect::<Vec<_>>(), [What::Move(0, 4), What::Move(1, -3), What::Key(30, true), What::Key(30, false), What::Click(1, true), What::Key(30, true), What::Key(30, false)]);
        assert_eq!(h.since(5), (vec![(5, What::Key(30, true)), (5, What::Key(30, false))], 7));
        for _ in 0..MOST { h.take(1, &Raw::Wheel(-120, false), 6); }
        assert!(h.since(3).0.len() == MOST && h.since(3).1 == MOST as u64 + 7 && !h.keys[30] && h.clicks[1]);
    }
}
