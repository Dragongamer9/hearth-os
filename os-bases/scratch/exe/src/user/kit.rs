//! What the bigger controls (lists, headers, tabs, rows of buttons) have in common: Microsoft's structs as they are in memory, telling the window around
//! them what happened, letting a program take part in the drawing, and writing a name where it stands.

use super::{edit, exists, input, look, msg, n::*, paint, w, Create, Named};
use crate::{gdi::{self, draw::{swap, Surf}, region::{Point, Rect}}, win::*};

/// A text that isn't one but a question: the program is asked each time (LPSTR_TEXTCALLBACK).
pub fn asks(p: usize) -> bool { p == usize::MAX || p == u32::MAX as usize }
pub unsafe fn text_at(p: usize, two: bool) -> String { if p == 0 || asks(p) { String::new() } else if two { wide(p as _) } else { narrow(p as _) } }
/// Puts a text into a program's room. Gives how many letters that was.
pub unsafe fn text_to(t: &str, to: usize, room: i32, two: bool) -> isize { if to == 0 || room <= 0 { return 0 } if two { super::convert::put_most(&crate::win::w(t), to as *mut u16, room as usize, true) as isize } else { super::convert::put_most(t.as_bytes(), to as *mut u8, room as usize, true) as isize } }

#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct LvItem { pub mask: u32, pub item: i32, pub sub: i32, pub state: u32, pub which: u32, pub text: usize, pub room: i32, pub image: i32, pub data: usize, pub indent: i32, pub group: i32, pub columns: u32, pub cols: usize, pub fmts: usize, pub igroup: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct LvColumn { pub mask: u32, pub fmt: u32, pub cx: i32, pub text: usize, pub room: i32, pub sub: i32, pub image: i32, pub order: i32, pub least: i32, pub usual: i32, pub ideal: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct LvFind { pub flags: u32, pub text: usize, pub data: usize, pub pt: Point, pub way: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct LvHit { pub pt: Point, pub flags: u32, pub item: i32, pub sub: i32, pub group: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct NmList { pub item: i32, pub sub: i32, pub new: u32, pub old: u32, pub changed: u32, pub pt: Point, pub data: usize, pub keys: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct HdItem { pub mask: u32, pub cx: i32, pub text: usize, pub bitmap: usize, pub room: i32, pub fmt: u32, pub data: usize, pub image: i32, pub order: i32, pub kind: u32, pub filter: usize, pub state: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct NmHeader { pub item: i32, pub button: i32, pub p: usize }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct TcItem { pub mask: u32, pub state: u32, pub which: u32, pub text: usize, pub room: i32, pub image: i32, pub data: usize }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct TbButton { pub image: i32, pub id: i32, pub state: u8, pub style: u8, pub rest: [u8; 6], pub data: usize, pub text: isize }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct TbInfo { pub size: u32, pub mask: u32, pub id: i32, pub image: i32, pub state: u8, pub style: u8, pub cx: u16, pub data: usize, pub text: usize, pub room: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct NmToolbar { pub id: i32, pub b: TbButton, pub room: i32, pub text: usize, pub r: Rect }
/// What's drawn (NMCUSTOMDRAW without its beginning), and what a list and a row of buttons add.
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct Drawn { pub stage: u32, pub dc: usize, pub r: Rect, pub spec: usize, pub state: u32, pub data: usize }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct DrawnList { pub d: Drawn, pub ink: u32, pub paper: u32, pub sub: i32, pub kind: u32, pub face: u32, pub effect: i32, pub phase: i32, pub part: i32, pub how: i32, pub text: Rect, pub align: u32 }
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct DrawnBar { pub d: Drawn, pub dither: usize, pub lines: usize, pub pen: usize, pub ink: u32, pub mark: u32, pub ink_hot: u32, pub face: u32, pub face_hot: u32, pub hot: u32, pub text: Rect, pub mode: i32, pub mode_hot: i32, pub gap: i32 }

/// WM_NOTIFY: who, its number and what happened (24 bytes), then what goes with it. What the program writes into that comes back.
#[repr(C)]
struct Note<T> { h: usize, id: usize, code: u32, gap: u32, body: T }
pub unsafe fn note<T: Copy>(h: usize, code: u32, body: &mut T) -> isize { note_to(w(h, |w| w.parent).unwrap_or(0), h, code, body) }
/// The same to a window that isn't the one around it.
pub unsafe fn note_to<T: Copy>(p: usize, h: usize, code: u32, body: &mut T) -> isize {
    let id = w(h, |w| w.id).unwrap_or(0);
    let mut n = Note { h, id, code, gap: 0, body: *body };
    let r = msg::send(p, WM_NOTIFY, id, &raw mut n as isize);
    *body = n.body;
    r
}
pub unsafe fn note_only(h: usize, code: u32) -> isize { note(h, code, &mut [0u64; 0]) }
/// Whether the window around it writes two bytes for a letter: it gets the notices of that kind.
pub fn wide_around(h: usize) -> bool { w(w(h, |w| w.parent).unwrap_or(0), |w| w.wide).unwrap_or(true) }

/// Paints a control: `f` gets the device context, its surface and the whole of it, with the font picked and letters that leave what's behind them.
pub unsafe fn painting(h: usize, font: usize, f: impl FnOnce(usize, &Surf, Rect)) {
    let mut p = paint::Ps::default();
    let d = paint::BeginPaint(h, &mut p);
    if d == 0 { return }
    let was = gdi::select(d, if font != 0 { font } else { gdi::GUI_FONT });
    gdi::SetBkMode(d, 1);
    if let Some(c) = gdi::dc(d) { f(d, &c.surf(), super::size_of(h, false)); }
    gdi::select(d, was);
    paint::EndPaint(h, &p);
}
/// One line of text, cut off with dots where it doesn't fit. `side`: 0 left, 1 in the middle, 2 right.
pub fn line(d: usize, t: &str, r: Rect, side: u32, ink: u32) { unsafe { gdi::SetTextColor(d, swap(ink)); } paint::text_in(d, t, &mut { r }, side | 0x8824); }
/// "The default" and "none", where a program may say a color.
pub const USUAL: u32 = 0xff00_0000;
pub const NONE: u32 = 0xffff_ffff;
pub fn color(c: u32, otherwise: u32) -> u32 { if matches!(c, USUAL | NONE) { otherwise } else { swap(c & 0xff_ffff) } }
pub fn font_of(font: usize) -> std::sync::Arc<gdi::text::Font> { if font == 0 { look::ui_font() } else { gdi::font(font) } }

/// A name that's being written where it stands: a field over it, until Enter, Esc or a click elsewhere.
struct Writing { of: usize, done: bool, tell: unsafe fn(usize, Option<String>) }
static WRITING: super::Kept<Writing> = super::Kept::new();
unsafe extern "win64" fn written(h: usize, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_GETDLGCODE => return (DLGC_WANTALLKEYS | DLGC_HASSETSEL) as isize,
        WM_KEYDOWN if matches!(a as u32, VK_RETURN | VK_ESCAPE) => { finish(h, a as u32 == VK_RETURN); return 0 }
        WM_CHAR if matches!(a, 9 | 13 | 27) => return 0,
        WM_KILLFOCUS => { let r = edit::edit(h, m, a, b); finish(h, true); return r }
        WM_NCDESTROY => { WRITING.take(h); }
        _ => {}
    }
    edit::edit(h, m, a, b)
}
unsafe fn finish(h: usize, keep: bool) {
    let Some((of, tell)) = WRITING.with(h, |x| (!std::mem::replace(&mut x.done, true)).then_some((x.of, x.tell))).flatten() else { return };
    let t = paint::said(h);
    if exists(of) { tell(of, keep.then_some(t)); }
    if exists(h) { super::destroy(h, true); }
}
/// Opens the field over `r` in the window `h`. `tell` hears what was written, or nothing when it was left.
pub unsafe fn write_over(h: usize, font: usize, r: Rect, t: &str, tell: unsafe fn(usize, Option<String>)) -> usize {
    let inst = w(h, |w| w.inst).unwrap_or(0);
    let e = super::create(Create { ex: 0, class: Named::Text("Edit".into()), text: crate::win::w(t), style: WS_CHILD | WS_BORDER | 0x80, x: r.l, y: r.t, w: r.w(), h: r.h(), parent: h, menu: 1, inst, with: 0 });
    if e == 0 { return 0 }
    WRITING.put(e, Writing { of: h, done: false, tell });
    w(e, |w| w.proc = written as *const () as usize);
    msg::send(e, WM_SETFONT, font, 0);
    msg::send(e, 0xb1, 0, -1);
    super::show(e, 5);
    input::focus(e);
    e
}
/// Ends it from outside, without keeping anything.
pub unsafe fn stop_writing(e: usize) { finish(e, false); }

/// What a click with these keys held means (NMITEMACTIVATE): Alt, Ctrl, Shift.
pub fn keys_held() -> u32 { input::held(VK_MENU) as u32 | (input::held(VK_CONTROL) as u32) << 1 | (input::held(VK_SHIFT) as u32) << 2 }
pub unsafe fn watch_leaving(h: usize) { let t = [24u32, 2, h as u32, (h as u64 >> 32) as u32, 0, 0]; input::TrackMouseEvent(t.as_ptr()); }
/// The default of a bar of its own: the height a row needs for its text and its picture.
pub fn row_for(font: usize, picture: i32, more: i32) -> i32 { (font_of(font).height() + look::scaled(more)).max(if picture > 0 { picture + look::scaled(4) } else { 0 }) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::STRUCTS;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_structs_are_microsofts() {
        let s = |n: &str| STRUCTS.iter().find(|s| s.0 == n).unwrap_or_else(|| panic!("{n} isn't in facts.rs"));
        let at = |n: &str, p: &str| s(n).3.iter().find(|x| x.0 == p).unwrap_or_else(|| panic!("{n} has no {p}")).1;
        macro_rules! same { ($t:ident $n:literal $more:literal: $($f:ident $p:literal),*) => { assert_eq!(size_of::<$t>() + $more, s($n).1, "{}", $n); $(assert_eq!(offset_of!($t, $f) + $more, at($n, $p), "{}.{}", $n, $p);)* } }
        same!(LvItem "LVITEMW" 0: item "iItem", sub "iSubItem", state "state", which "stateMask", text "pszText", room "cchTextMax", image "iImage", data "lParam", indent "iIndent", group "iGroupId", columns "cColumns", igroup "iGroup");
        same!(LvColumn "LVCOLUMNW" 0: fmt "fmt", cx "cx", text "pszText", room "cchTextMax", sub "iSubItem", image "iImage", order "iOrder", least "cxMin", ideal "cxIdeal");
        same!(LvFind "LVFINDINFOW" 0: text "psz", data "lParam", pt "pt", way "vkDirection");
        same!(LvHit "LVHITTESTINFO" 0: flags "flags", item "iItem", sub "iSubItem");
        same!(HdItem "HDITEMW" 0: cx "cxy", text "pszText", bitmap "hbm", room "cchTextMax", fmt "fmt", data "lParam", image "iImage", order "iOrder", filter "pvFilter", state "state");
        same!(TcItem "TCITEMW" 0: state "dwState", which "dwStateMask", text "pszText", room "cchTextMax", image "iImage", data "lParam");
        same!(TbButton "TBBUTTON" 0: id "idCommand", state "fsState", style "fsStyle", data "dwData", text "iString");
        same!(TbInfo "TBBUTTONINFOW" 0: mask "dwMask", id "idCommand", image "iImage", state "fsState", style "fsStyle", cx "cx", data "lParam", text "pszText", room "cchText");
        // (these come after the beginning that every notice has)
        assert_eq!((s("NMHDR").1, offset_of!(Note<u64>, body), offset_of!(Note<u32>, body)), (24, 24, 24));
        same!(NmList "NMITEMACTIVATE" 24: item "iItem", sub "iSubItem", new "uNewState", old "uOldState", changed "uChanged", pt "ptAction", data "lParam", keys "uKeyFlags");
        same!(NmHeader "NMHEADERW" 24: button "iButton", p "pitem");
        same!(NmToolbar "NMTOOLBARW" 24: b "tbButton", room "cchText", text "pszText", r "rcButton");
        same!(Drawn "NMCUSTOMDRAW" 24: stage "dwDrawStage", dc "hdc", r "rc", spec "dwItemSpec", state "uItemState", data "lItemlParam");
        same!(DrawnList "NMLVCUSTOMDRAW" 24: ink "clrText", paper "clrTextBk", sub "iSubItem", face "clrFace", text "rcText", align "uAlign");
        same!(DrawnBar "NMTBCUSTOMDRAW" 24: pen "hpenLines", ink "clrText", face "clrBtnFace", hot "clrHighlightHotTrack", text "rcText", gap "iListGap");
    }
}
