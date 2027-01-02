//! The windows that ask something (comdlg32's for colors, fonts and printers, comctl32's task dialog), made of the same controls as everything else of ours.
//! Each is a file in ask/; what they have in common is here. A program's own pieces in them (a dialog template) aren't taken in, its hook is.

use super::*;
use crate::{com::{long, place}, gdi::draw::Surf, user::kit};

#[path = "ask/color.rs"]
pub mod color;
#[path = "ask/font.rs"]
pub mod font;
#[path = "ask/print.rs"]
pub mod print;
#[path = "ask/task.rs"]
pub mod task;

pub fn find(name: &str) -> Option<usize> { color::find(name).or_else(|| font::find(name)).or_else(|| print::find(name)).or_else(|| task::find(name)) }
pub fn sig(name: &str) -> Option<crate::win::Sig> { color::sig(name).or_else(|| font::sig(name)).or_else(|| print::sig(name)).or_else(|| task::sig(name)) }

/// A struct of the program's where it is, its parts by Microsoft's names: in a 32 bit program they're at other places, and the words here stay the same.
#[derive(Clone, Copy)]
pub struct Theirs { pub at: usize, name: &'static str }
impl Theirs {
    pub fn new(at: usize, name: &'static str) -> Theirs { Theirs { at, name } }
    fn spot(&self, part: &str) -> usize { self.at + place(self.name, part) }
    pub unsafe fn two(&self, part: &str) -> u16 { (self.spot(part) as *const u16).read_unaligned() }
    pub unsafe fn four(&self, part: &str) -> u32 { (self.spot(part) as *const u32).read_unaligned() }
    pub unsafe fn long(&self, part: &str) -> usize { if long() == 4 { self.four(part) as usize } else { (self.spot(part) as *const usize).read_unaligned() } }
    pub unsafe fn text(&self, part: &str, two: bool) -> String { kit::text_at(self.long(part), two) }
    pub unsafe fn set_two(&self, part: &str, v: u16) { (self.spot(part) as *mut u16).write_unaligned(v) }
    pub unsafe fn set_four(&self, part: &str, v: u32) { (self.spot(part) as *mut u32).write_unaligned(v) }
    pub unsafe fn set_long(&self, part: &str, v: usize) { if long() == 4 { self.set_four(part, v as u32) } else { (self.spot(part) as *mut usize).write_unaligned(v) } }
    /// How long it is, as Microsoft has it: a program that says another size means something else.
    pub fn size(&self) -> usize { crate::facts::STRUCTS.iter().find(|s| s.0 == self.name).map_or(0, |s| if long() == 4 { s.2 } else { s.1 }) }
}

/// A function of the program's that sees every message of the window first. What it says yes to is done with.
#[derive(Clone, Copy, Default)]
pub struct Hook { f: usize, wide: bool }
impl Hook {
    pub fn new(on: bool, f: usize, wide: bool) -> Hook { Hook { f: if on && f != 0 { crate::old::back(f) } else { 0 }, wide } }
    pub unsafe fn says(&self, h: usize, m: u32, a: usize, b: isize) -> bool { self.f != 0 && convert::call(self.f, self.wide, true, h, m, a, b) as i32 != 0 }
}

/// A window that asks, and the one that waits for it.
pub struct Asking { pub h: usize, parent: usize, on: bool }
/// Makes an empty one in the middle of the window it belongs to, `cw` wide and `ch` high inside. `f` is its procedure, as a dialog has one.
pub unsafe fn window(parent: usize, title: &str, (cw, ch): (i32, i32), f: unsafe extern "win64" fn(usize, u32, usize, isize) -> isize, default: u32, style: u32) -> Option<Asking> {
    let parent = if parent == 0 || parent == crate::user::DESKTOP || !exists(parent) { us(|u| if u.active != 0 && u.wins[&u.active].thread == crate::user::me() { u.active } else { 0 }) } else { crate::user::top_of(parent) };
    let on = parent != 0 && w(parent, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    if on { input::ReleaseCapture(); input::EnableWindow(parent, 0); }
    let o = if parent != 0 { crate::user::rect_of(parent) } else { look::work() };
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | style;
    let fr = crate::user::frame(style, 0, false);
    let (fw, fh) = (cw + fr.l + fr.r, ch + fr.t + fr.b);
    // (never off the screen: one that's bigger than its window would begin above it)
    let wa = look::work();
    let (x, y) = ((o.l + (o.w() - fw) / 2).min(wa.r - fw).max(wa.l), (o.t + (o.h() - fh) / 2).min(wa.b - fh).max(wa.t));
    let h = crate::user::create(Create { ex: 0, class: Named::Text("#32770".into()), text: crate::win::w(title), style, x, y, w: fw, h: fh, parent, menu: 0, inst: 0, with: 0 });
    if h == 0 { if on { input::EnableWindow(parent, 1); } return None }
    ALL.put(h, Dlg { wide: true, font: 0, own: false, end: None, default, units: units(&look::ui_font()) });
    set_room(h, PROC, f as *const () as usize);
    Some(Asking { h, parent, on })
}
impl Asking {
    /// Shows it, with the keys on `first`, until it's ended.
    pub unsafe fn answer(self, first: usize) -> isize {
        if !exists(self.h) { if self.on { input::EnableWindow(self.parent, 1); } return 0 }
        let first = if first != 0 { first } else { next_tab(self.h, 0, false) };
        w(self.h, |w| w.last_focus = first);
        if seen_or_ended(self.h) { return wait_for(self.h, self.parent, self.on) }
        crate::user::show(self.h, 5);
        pick_up(self.h, first);
        wait_for(self.h, self.parent, self.on)
    }
}
/// A control in one: its kind, its text and its number.
pub unsafe fn kid(h: usize, class: &str, text: &str, style: u32, r: Rect, id: usize) -> usize {
    let k = crate::user::create(Create { ex: WS_EX_NOPARENTNOTIFY, class: Named::Text(class.into()), text: crate::win::w(text), style: style | WS_CHILD | WS_VISIBLE, x: r.l, y: r.t, w: r.w(), h: r.h(), parent: h, menu: id, inst: 0, with: 0 });
    msg::send(k, WM_SETFONT, gdi::SYSTEM_FONT, 0);
    k
}
pub fn label_font() -> std::sync::Arc<Font> { gdi::font(gdi::SYSTEM_FONT) }
pub fn wide_of(f: &Font, t: &str) -> i32 { f.width(&crate::win::w(&paint::amp(t).0)) }
pub unsafe fn label(h: usize, text: &str, r: Rect) -> usize { kid(h, "Static", text, 0, r, 0xffff) }
/// The row of buttons at the bottom right. Gives the one that Enter presses.
pub unsafe fn buttons(h: usize, (cw, ch): (i32, i32), all: &[(&str, usize)], default: usize) -> usize {
    let (s, f) = (look::scaled, label_font());
    let wide: Vec<i32> = all.iter().map(|b| (wide_of(&f, b.0) + s(36)).max(s(88))).collect();
    let mut x = cw - s(20) - wide.iter().sum::<i32>() - s(10) * (all.len() as i32 - 1);
    let mut first = 0;
    for (i, (b, wd)) in all.iter().zip(wide).enumerate() {
        let k = kid(h, "Button", b.0, WS_TABSTOP | if b.1 == default { 1 } else { 0 } | if i == 0 { WS_GROUP } else { 0 }, Rect::new(x, ch - s(52), x + wd, ch - s(20)), b.1);
        if b.1 == default { first = k; }
        x += wd + s(10);
    }
    first
}
/// The program is asked to help: the message it has registered for that goes to its window.
pub unsafe fn help(h: usize, parent: usize, p: usize) { if exists(parent) { let n = convert::w0("commdlg_help"); msg::send(parent, misc_message(&n), h, p as isize); } }
pub unsafe fn misc_message(name: &[u16]) -> u32 { crate::user::misc::RegisterWindowMessageW(name.as_ptr()) }

// ---- pieces that are only for these windows: what they draw and hear is a function
type Piece = unsafe fn(usize, u32, usize, isize) -> Option<isize>;
static PIECES: Kept<Piece> = Kept::new();
pub unsafe extern "win64" fn piece_proc(h: usize, m: u32, a: usize, b: isize) -> isize {
    if let Some(f) = PIECES.with(h, |f| *f) { if let Some(r) = f(h, m, a, b) { if m == WM_NCDESTROY { PIECES.take(h); } return r } }
    match m { WM_NCDESTROY => { PIECES.take(h); 0 } WM_ERASEBKGND => 1, WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE => { paint::again(h); 0 } _ => msg::DefWindowProcW(h, m, a, b) }
}
pub unsafe fn piece(h: usize, f: Piece, style: u32, r: Rect, id: usize) -> usize {
    let k = kid(h, "BrackhornPiece", "", style, r, id);
    PIECES.put(k, f);
    k
}
pub fn parent_of(h: usize) -> usize { w(h, |w| w.parent).unwrap_or(0) }
pub fn id_of(h: usize) -> usize { w(h, |w| w.id).unwrap_or(0) }
pub fn has_keys(h: usize) -> bool { us(|u| u.focus) == h }
/// The line around what has the keys.
pub fn marked(s: &Surf, r: Rect, round: f32) { if input::cues() { s.round(r, round, None, Some((look::look().text, look::fine(1.5)))); } }
/// Paints a piece on what's behind it.
pub unsafe fn drawn(h: usize, f: impl FnOnce(usize, &Surf, Rect)) { kit::painting(h, gdi::SYSTEM_FONT, |d, s, r| { s.solid(r, paint::behind(h)); f(d, s, r) }) }
/// Whether a check or a choice is on, and turning it.
pub unsafe fn pressed(h: usize, id: usize) -> bool { let b = GetDlgItem(h, id as i32); b != 0 && msg::send(b, 0xf0, 0, 0) == 1 }
pub unsafe fn press(h: usize, id: usize, on: bool) { msg::send(GetDlgItem(h, id as i32), 0xf1, on as usize, 0); }

#[cfg(test)]
mod tests {
    use crate::facts::STRUCTS;

    #[test]
    fn every_part_thats_asked_for_by_name_is_one_of_microsofts() {
        // (a name that's written wrong would be the struct's beginning)
        let print = include_str!("ask/print.rs");
        let part = |from: &str, to: &str| print.split(from).nth(1).unwrap().split(to).next().unwrap();
        let (a, b, c) = (part("unsafe fn print(", "unsafe fn print_ex("), part("unsafe fn print_ex(", "unsafe fn page_setup("), part("unsafe fn page_setup(", "win! {"));
        for (file, name) in [(include_str!("ask/color.rs"), "CHOOSECOLORW"), (include_str!("ask/font.rs"), "CHOOSEFONTW"), (a, "PRINTDLGW"), (b, "PRINTDLGEXW"), (c, "PAGESETUPDLGW")] {
            let s = STRUCTS.iter().find(|s| s.0 == name).unwrap_or_else(|| panic!("{name} isn't in facts.rs"));
            let mut n = 0;
            for x in file.split("p.").skip(1) {
                let Some((f, rest)) = x.split_once("(\"") else { continue };
                if !matches!(f, "two" | "four" | "long" | "text" | "set_two" | "set_four" | "set_long") { continue }
                let part = rest.split('"').next().unwrap();
                assert!(s.3.iter().any(|p| p.0 == part), "{name} has no {part}");
                n += 1;
            }
            assert!(n > 4, "{name}: {n}");
        }
    }
}
