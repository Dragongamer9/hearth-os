//! A field that takes keys as they're pressed, to pick which ones do something (msctls_hotkey32): "Ctrl + Alt + K".

use super::{kit::*, input, look, msg, n::*, paint, us, w, Kept};
use crate::facts::ui::*;

/// `key` and `with` (Shift 1, Ctrl 2, Alt 4, a key of the block beside the letters 8): what's picked. `no`: together with which of those a key won't do, and
/// what is taken then.
#[derive(Default)]
struct Keys { key: u8, with: u8, font: usize, no: (u32, u8) }
static ALL: Kept<Keys> = Kept::new();
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Keys) -> T) -> T { ALL.with(h, f).unwrap_or_default() }

fn name(key: u32, far: bool) -> String {
    match key {
        0x30..=0x39 | 0x41..=0x5a => (key as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", key - 0x6f),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        _ => match key { 0x08 => "Backspace", 0x09 => "Tab", 0x0d if far => "Num Enter", 0x0d => "Enter", 0x13 => "Pause", 0x14 => "Caps Lock", 0x1b => "Esc", 0x20 => "Space", 0x21 => "Page Up", 0x22 => "Page Down", 0x23 => "End", 0x24 => "Home", 0x25 => "Left", 0x26 => "Up", 0x27 => "Right", 0x28 => "Down", 0x2c => "Print Screen", 0x2d => "Insert", 0x2e => "Delete", 0x6a => "Num *", 0x6b => "Num +", 0x6d => "Num -", 0x6e => "Num .", 0x6f => "Num /", 0x90 => "Num Lock", 0x91 => "Scroll Lock", 0xba => ";", 0xbb => "=", 0xbc => ",", 0xbd => "-", 0xbe => ".", 0xbf => "/", 0xc0 => "`", 0xdb => "[", 0xdc => "\\", 0xdd => "]", 0xde => "'", _ => return format!("Key {key}") }.into(),
    }
}
fn said(key: u8, with: u8) -> String {
    if key == 0 && with & 7 == 0 { return "None".into() }
    let mut t = String::new();
    for (bit, n) in [(HOTKEYF_CONTROL, "Ctrl + "), (HOTKEYF_SHIFT, "Shift + "), (HOTKEYF_ALT, "Alt + ")] { if with as u32 & bit != 0 { t += n; } }
    if key != 0 { t += &name(key as u32, with as u32 & HOTKEYF_EXT != 0); }
    t
}
/// What's taken instead where the program doesn't want these together.
fn allowed(with: u8, no: (u32, u8)) -> u8 {
    let kind = match with & 7 { 0 => HKCOMB_NONE, 1 => HKCOMB_S, 2 => HKCOMB_C, 4 => HKCOMB_A, 3 => HKCOMB_SC, 5 => HKCOMB_SA, 6 => HKCOMB_CA, _ => HKCOMB_SCA };
    if no.0 & kind != 0 { with & 8 | no.1 & 7 } else { with }
}
unsafe fn set(h: usize, key: u8, with: u8) {
    let was = get(h, |k| { let was = (k.key, k.with); (k.key, k.with) = (key, with); was });
    paint::again(h);
    // (the window around it hears of it as of a box to type in: EN_CHANGE)
    if was != (key, with) { super::button::notify(h, 0x300); }
}
fn held() -> u8 { (input::held(VK_SHIFT) as u32 * HOTKEYF_SHIFT | input::held(VK_CONTROL) as u32 * HOTKEYF_CONTROL | input::held(VK_MENU) as u32 * HOTKEYF_ALT) as u8 }

pub unsafe extern "win64" fn keys(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Keys::default()); w(h, |w| { w.style &= !WS_BORDER; w.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); }); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let (key, with, font) = get(h, |k| (k.key, k.with, k.font));
            painting(h, font, |d, s, r| {
                let (l, off, focus) = (look::look(), w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(false), us(|u| u.focus) == h);
                s.solid(r, paint::behind(h));
                s.round(r, look::fine(6.0), Some(if off { l.page } else { l.field }), Some(if focus { (l.accent, look::fine(1.5)) } else { (l.field_line, look::fine(1.0).max(1.0)) }));
                let none = key == 0 && with & 7 == 0;
                line(d, &if none && focus { "Press keys".into() } else { said(key, with) }, r.inner(look::scaled(9), 0), 0, if off || none { l.dim } else { l.text });
            });
            0
        }
        WM_SETFONT => { get(h, |k| k.font = a); paint::again(h); 0 }
        WM_GETFONT => get(h, |k| k.font) as isize,
        WM_ENABLE | WM_SETFOCUS | WM_KILLFOCUS | WM_SIZE => { paint::again(h); 0 }
        WM_LBUTTONDOWN => { input::focus(h); 0 }
        WM_GETDLGCODE => (DLGC_WANTCHARS | DLGC_WANTARROWS) as isize,
        WM_CHAR | WM_SYSCHAR | WM_DEADCHAR => 0,
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let k = a as u32;
            // (Alt and F4 close the window, and Alt and Space open its menu, as everywhere)
            if m == WM_SYSKEYDOWN && matches!(k, VK_F4 | VK_SPACE) && held() as u32 & 7 == HOTKEYF_ALT { return msg::DefWindowProcW(h, m, a, b) }
            let with = held();
            match k {
                VK_SHIFT | VK_CONTROL | VK_MENU | 0xa0..=0xa5 => set(h, 0, with),
                // (these alone take away what was picked)
                VK_BACK | VK_DELETE | VK_ESCAPE | VK_SPACE | VK_RETURN | VK_TAB if with == 0 => set(h, 0, 0),
                _ => { let far = b >> 24 & 1 != 0; let no = get(h, |k| k.no); set(h, k as u8, allowed(with | if far { HOTKEYF_EXT as u8 } else { 0 }, no)) }
            }
            0
        }
        // (let go before another key came: that was nothing)
        WM_KEYUP | WM_SYSKEYUP => { if get(h, |k| k.key) == 0 { set(h, 0, held()); } 0 }
        WM_GETTEXT => { let (k, w) = get(h, |k| (k.key, k.with)); super::convert::put_most(&crate::win::w(&said(k, w)), b as *mut u16, a, true) }
        WM_GETTEXTLENGTH => { let (k, w) = get(h, |k| (k.key, k.with)); said(k, w).encode_utf16().count() as isize }
        HKM_SETHOTKEY => { get(h, |k| (k.key, k.with) = (a as u8, (a >> 8) as u8)); paint::again(h); 0 }
        HKM_GETHOTKEY => get(h, |k| if k.key == 0 { 0 } else { k.key as isize | (k.with as isize) << 8 }),
        HKM_SETRULES => { get(h, |k| k.no = (a as u32, b as u8)); 0 }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_said_as_people_say_them() {
        assert_eq!((said(0, 0), said(0x4b, 6), said(0x70, 0), said(0, 3), said(0x0d, 8)), ("None".into(), "Ctrl + Alt + K".into(), "F1".into(), "Ctrl + Shift + ".into(), "Num Enter".into()));
        // a key alone isn't wanted: Ctrl and Alt are put before it
        assert_eq!((allowed(0, (HKCOMB_NONE | HKCOMB_S, 6)), allowed(9, (HKCOMB_NONE | HKCOMB_S, 6)), allowed(2, (HKCOMB_NONE, 6))), (6, 14, 2));
    }
}
