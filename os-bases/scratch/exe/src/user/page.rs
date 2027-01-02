//! Windows of our own around an installer (msi/ask.rs): one that says what it is, shows its licence and asks, and one that says how far it is. Made of
//! the same parts as the boxes that say something, so they look and work like those.

use super::super::{create, destroy, frame, show};
use super::*;

unsafe fn window(title: &str, cw: i32, ch: i32, default: u32, proc: usize) -> usize {
    let fr = frame(WS_POPUP | WS_CAPTION, 0, false);
    let (o, fw, fh) = (look::work(), cw + fr.l + fr.r, ch + fr.t + fr.b);
    let h = create(Create { ex: 0, class: Named::Text("#32770".into()), text: crate::win::w(title), style: WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, x: o.l + (o.w() - fw) / 2, y: o.t + (o.h() - fh) / 2, w: fw, h: fh, parent: 0, menu: 0, inst: 0, with: 0 });
    if h == 0 { return 0 }
    ALL.put(h, Dlg { wide: true, font: 0, own: false, end: None, default, units: units(&look::ui_font()) });
    set_room(h, PROC, proc);
    h
}
unsafe fn part(h: usize, class: &str, text: &str, style: u32, ex: u32, r: Rect, id: usize) -> usize {
    let k = create(Create { ex: WS_EX_NOPARENTNOTIFY | ex, class: Named::Text(class.into()), text: crate::win::w(text), style: style | WS_CHILD | WS_VISIBLE, x: r.l, y: r.t, w: r.w(), h: r.h(), parent: h, menu: id, inst: 0, with: 0 });
    msg::send(k, WM_SETFONT, gdi::SYSTEM_FONT, 0);
    k
}
fn bold() -> usize { let name = crate::win::w("Segoe UI\0"); unsafe { gdi::CreateFontW(-look::scaled(20), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 0, 0, name.as_ptr()) } }

/// Says `head` large and `says` under it, and when there's one a long text to read in a box. True when `yes` is pressed.
pub unsafe fn ask(title: &str, head: &str, says: &str, long: &str, yes: &str) -> bool {
    if !desk::there() { eprintln!("{head}\n{says}"); return true }
    let (s, font) = (look::scaled, gdi::font(gdi::SYSTEM_FONT));
    let (scw, sch) = { let r = look::work(); (r.w(), r.h()) };
    let cw = s(if long.is_empty() { 440 } else { 560 }).min(scw - s(40));
    let big = bold();
    let bf = gdi::font(big);
    let (hl, sl) = (paint::lines(&bf, head, cw - s(48), true), paint::lines(&font, says, cw - s(48), true));
    let (hh, sh) = (hl.len() as i32 * bf.height(), sl.len() as i32 * font.height());
    let top = s(22) + hh + s(8) + sh + s(18);
    let room = if long.is_empty() { 0 } else { s(260).min(sch - top - s(150)).max(s(80)) };
    let ch = top + room + if room > 0 { s(18) } else { 0 } + s(32) + s(20);
    let h = window(title, cw, ch, 1, answer as *const () as usize);
    if h == 0 { return false }
    let t = part(h, "Static", &hl.join("\n"), 0x80, 0, Rect::new(s(24), s(22), cw - s(24), s(22) + hh), 0xfffe);
    msg::send(t, WM_SETFONT, big, 0);
    part(h, "Static", &sl.join("\n"), 0x80, 0, Rect::new(s(24), s(22) + hh + s(8), cw - s(24), s(22) + hh + s(8) + sh), 0xffff);
    if room > 0 {
        // (read only, and as many lines as it takes)
        let e = part(h, "RichEdit20W", "", WS_VSCROLL | WS_TABSTOP | 0x804, WS_EX_CLIENTEDGE, Rect::new(s(24), top, cw - s(24), top + room), 30);
        let t = convert::w0(long);
        msg::send(e, WM_SETTEXT, 0, t.as_ptr() as isize);
        msg::send(e, 0xb1, 0, 0);
    }
    let mut x = cw - s(24);
    let mut first = 0;
    for (t, id) in [("Cancel", 2usize), (yes, 1)] {
        let wd = (font.width(&crate::win::w(t)) + s(36)).max(s(96));
        let b = part(h, "Button", t, WS_TABSTOP | (id == 1) as u32, 0, Rect::new(x - wd, ch - s(52), x, ch - s(20)), id);
        if id == 1 { first = b; }
        x -= wd + s(10);
    }
    w(h, |w| w.last_focus = first);
    show(h, 5);
    input::focus(first);
    wait_for(h, 0, false) == 1
}

/// Cancel, Escape and the window's own X: kept for the loop below, the window stays.
unsafe extern "win64" fn off_pressed(h: usize, m: u32, a: usize, _b: isize) -> isize { if m == WM_COMMAND && a & 0xffff == 2 && a >> 16 == 0 { set_room(h, 16, 1); return 1 } 0 }

/// The window that says how far it is, while `done` isn't so. `now` gives what to say and how far of a thousand, when that has changed; `off` is told
/// when somebody wants it to stop.
pub unsafe fn while_it_goes(title: &str, head: &str, mut now: impl FnMut() -> Option<(String, u32)>, off: &dyn Fn(), done: &dyn Fn() -> bool) {
    if !desk::there() { while !done() { std::thread::sleep(std::time::Duration::from_millis(20)); now(); } return }
    let (s, font) = (look::scaled, gdi::font(gdi::SYSTEM_FONT));
    let cw = s(440).min(look::work().w() - s(40));
    let ch = s(22) + font.height() * 2 + s(8) + s(14) + s(20) + s(32) + s(20);
    let h = window(title, cw, ch, 2, off_pressed as *const () as usize);
    if h == 0 { while !done() { std::thread::sleep(std::time::Duration::from_millis(20)); } return }
    let y = s(22);
    let t = part(h, "Static", head, 0x80 | 0xc, 0, Rect::new(s(24), y, cw - s(24), y + font.height()), 0xfffe);
    let what = part(h, "Static", "", 0x80 | 0xc, 0, Rect::new(s(24), y + font.height() + s(4), cw - s(24), y + font.height() * 2 + s(4)), 0xffff);
    let bar = part(h, "msctls_progress32", "", 0, 0, Rect::new(s(24), y + font.height() * 2 + s(12), cw - s(24), y + font.height() * 2 + s(26)), 31);
    msg::send(bar, 0x406, 0, 1000);
    let wd = (font.width(&crate::win::w("Cancel")) + s(36)).max(s(96));
    let b = part(h, "Button", "Cancel", WS_TABSTOP | 1, 0, Rect::new(cw - s(24) - wd, ch - s(52), cw - s(24), ch - s(20)), 2);
    w(h, |w| w.last_focus = b);
    show(h, 5);
    input::focus(b);
    let (off_said, text) = (std::cell::Cell::new(false), |h: usize, t: &str| { let t = convert::w0(t); msg::send(h, WM_SETTEXT, 0, t.as_ptr() as isize); });
    let now = std::cell::RefCell::new(&mut now);
    msg::until(|m| is_for(h, m), &|| {
        if let Some((t, k)) = (now.borrow_mut())() { if !t.is_empty() && !off_said.get() { text(what, &t); } msg::send(bar, 0x402, k as usize, 0); }
        if exists(h) && room(h, 16) == 1 && !off_said.replace(true) { text(t, "Putting everything back as it was…"); text(what, ""); input::EnableWindow(b, 0); off(); }
        done()
    });
    if exists(h) { destroy(h, true); }
}
