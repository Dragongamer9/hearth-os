//! Picking a font (ChooseFont): its name, how thick and how slanted, how big, lines through it and its color, with letters to look at.

use super::*;
use crate::{facts::ui::*, gdi::draw::swap};

/// `color` as 0xRRGGBB. `before`: what the program had, whose other parts are given back as they were.
struct Fonts { p: Theirs, hook: Hook, flags: u32, color: u32, before: Asked, busy: bool }
static OPEN: Kept<Fonts> = Kept::new();

const NAME: usize = 1152; const NAMES: usize = 1136; const STYLES: usize = 1137; const SIZE: usize = 1154; const SIZES: usize = 1138;
const STRIKE: usize = 1040; const UNDER: usize = 1041; const COLOR: usize = 1139; const SAMPLE: usize = 1092; const APPLY: usize = 1026; const HELP: usize = 1038;
const KINDS: [(&str, i32, bool); 4] = [("Regular", 400, false), ("Italic", 400, true), ("Bold", 700, false), ("Bold Italic", 700, true)];
const USUAL: [i32; 17] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72, 96];

/// Tenths of a point to what Windows calls a height, and back.
pub fn height(tenths: i32, dpi: i32) -> i32 { -((tenths as i64 * dpi as i64 + 360) / 720) as i32 }
pub fn tenths(a: &Asked, dpi: i32) -> i32 { let em = if a.height < 0 { -a.height as f64 } else { Font::new(a.clone(), 1.0).em as f64 }; (em * 720.0 / dpi as f64 / 5.0).round() as i32 * 5 }
/// "10" or "10.5" in tenths.
pub fn size_read(t: &str) -> Option<i32> { let v: f64 = t.trim().replace(',', ".").parse().ok()?; (0.5..=1600.0).contains(&v).then(|| (v * 10.0).round() as i32) }
fn size_said(v: i32) -> String { if v % 10 == 0 { (v / 10).to_string() } else { format!("{}.{}", v / 10, v % 10) } }

unsafe fn row(h: usize, id: usize) -> i32 { msg::send(GetDlgItem(h, id as i32), 0x188, 0, 0) as i32 }
unsafe fn in_list(h: usize, id: usize, i: i32) -> String { let l = GetDlgItem(h, id as i32); let n = msg::send(l, 0x18a, i as usize, 0); if i < 0 || n < 0 { return String::new() } let mut v = vec![0u16; n as usize + 2]; msg::send(l, 0x189, i as usize, v.as_mut_ptr() as isize); wide(v.as_ptr()) }
unsafe fn find_in(h: usize, id: usize, t: &str, whole: bool) -> i32 { if t.is_empty() { return -1 } let t = convert::w0(t); msg::send(GetDlgItem(h, id as i32), if whole { 0x1a2 } else { 0x18f }, usize::MAX, t.as_ptr() as isize) as i32 }
unsafe fn put_row(h: usize, id: usize, i: i32) { let l = GetDlgItem(h, id as i32); msg::send(l, 0x186, i as isize as usize, 0); if i > 2 { msg::send(l, 0x197, (i - 2) as usize, 0); } }

/// What's picked now.
unsafe fn now(h: usize) -> Option<(Asked, i32, usize)> {
    let (flags, before) = OPEN.with(h, |o| (o.flags, o.before.clone()))?;
    let typed = paint::said(GetDlgItem(h, NAME as i32)).trim().to_string();
    let i = find_in(h, NAMES, &typed, true);
    let name = if i >= 0 { in_list(h, NAMES, i) } else { typed };
    let k = row(h, STYLES).clamp(0, 3) as usize;
    let size = size_read(&paint::said(GetDlgItem(h, SIZE as i32)))?;
    let effects = flags & CF_EFFECTS != 0;
    Some((Asked { height: height(size, look::dpi()), width: 0, turn: 0, weight: KINDS[k].1, italic: KINDS[k].2, under: effects && pressed(h, UNDER), strike: effects && pressed(h, STRIKE), name, ..before }, size, k))
}

/// Letters in the font that's picked.
unsafe fn sample(k: usize, m: u32, _a: usize, _b: isize) -> Option<isize> {
    if m != WM_PAINT { return None }
    let h = parent_of(k);
    let (a, color) = (now(h), OPEN.with(h, |o| if o.flags & CF_EFFECTS != 0 { Some(o.color) } else { None }).flatten());
    drawn(k, |_, s, r| {
        let l = look::look();
        // (black on dark wouldn't be seen: a color of its own stands on the paper it's most likely meant for)
        let dark = |c: u32| (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114 < 90_000;
        let paper = match color { Some(c) if c != l.text && dark(c) => 0xffffff, _ => l.field };
        s.round(r, look::fine(8.0), Some(paper), Some((l.field_line, look::fine(1.0))));
        let Some((a, ..)) = a else { return };
        let f = Font::new(a, 1.0);
        let t: Vec<u16> = crate::win::w("AaBbYyZz 123");
        let (x, y) = (r.l + ((r.w() - f.width(&t)) / 2).max(look::scaled(10)), r.t + (r.h() - f.height()) / 2 + f.up);
        f.draw(s, x, y, &f.laid(&t, 0), color.unwrap_or(l.text), Some(&r.inner(look::scaled(4), look::scaled(2))));
    });
    Some(0)
}
/// The button with the letters' color on it.
unsafe fn swatch(k: usize, m: u32, a: usize, _b: isize) -> Option<isize> {
    let h = parent_of(k);
    Some(match m {
        WM_PAINT => {
            let c = OPEN.with(h, |o| o.color).unwrap_or(0);
            drawn(k, |d, s, r| {
                let l = look::look();
                s.round(r, look::fine(6.0), Some(l.field), Some((l.field_line, look::fine(1.0))));
                let z = look::scaled(14);
                let q = Rect::new(r.l + look::scaled(8), (r.h() - z) / 2, r.l + look::scaled(8) + z, (r.h() + z) / 2);
                s.round(q, look::fine(4.0), Some(c), Some((l.line, look::fine(1.0))));
                kit::line(d, &format!("#{c:06X}"), Rect::new(q.r + look::scaled(8), r.t, r.r - look::scaled(8), r.b), 0, l.text);
                if has_keys(k) { marked(s, r, look::fine(6.0)); }
            });
            0
        }
        WM_LBUTTONDOWN => { input::focus(k); msg::post(h, WM_COMMAND, COLOR, k as isize); 0 }
        WM_KEYUP if a as u32 == VK_SPACE => { msg::post(h, WM_COMMAND, COLOR, k as isize); 0 }
        WM_GETDLGCODE => 0,
        _ => return None,
    })
}
unsafe fn look_again(h: usize) { let k = GetDlgItem(h, SAMPLE as i32); if k != 0 { paint::again(k); } }

/// Writes what's picked where the program wants it.
unsafe fn tell(p: &Theirs, wide: bool, a: &Asked, size: i32, kind: usize, color: u32) {
    let to = p.long("lpLogFont");
    if to != 0 { let b = gdi::font_bytes(a, wide); std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, b.len()); }
    p.set_four("iPointSize", size as u32);
    if p.four("Flags") & CF_EFFECTS != 0 { p.set_four("rgbColors", swap(color)); }
    let style = p.long("lpszStyle");
    if style != 0 && p.four("Flags") & CF_USESTYLE != 0 { kit::text_to(KINDS[kind].0, style, 32, wide); }
    p.set_two("nFontType", (SCREEN_FONTTYPE | [REGULAR_FONTTYPE, ITALIC_FONTTYPE, BOLD_FONTTYPE, BOLD_FONTTYPE | ITALIC_FONTTYPE][kind]) as u16);
}

unsafe extern "win64" fn window_proc(h: usize, m: u32, a: usize, b: isize) -> isize {
    let Some((p, hook, flags, busy)) = OPEN.with(h, |o| (o.p, o.hook, o.flags, o.busy)) else { return 0 };
    if hook.says(h, m, a, b) { return 1 }
    let both_wide = hook.wide;
    match m {
        // (a hook asks for what's picked, or picks something itself)
        0x401 => { if let Some((a, ..)) = now(h) { let v = gdi::font_bytes(&a, both_wide); std::ptr::copy_nonoverlapping(v.as_ptr(), b as *mut u8, v.len()); } return 1 }
        0x465 => { let a = if both_wide { gdi::asked_w(b as _) } else { gdi::asked_a(b as _) }; fill(h, &a); return 1 }
        WM_COMMAND => {}
        _ => return 0,
    }
    if busy { return 1 }
    match (a & 0xffff, a >> 16) {
        (1, 0) => {
            let typed = paint::said(GetDlgItem(h, NAME as i32));
            let Some((a, size, kind)) = now(h) else { dialog_say(h, "Type a number for the size."); return 1 };
            if flags & CF_FORCEFONTEXIST != 0 && find_in(h, NAMES, typed.trim(), true) < 0 { dialog_say(h, &format!("There is no font named “{}”. Pick one from the list.", typed.trim())); return 1 }
            let (least, most) = (p.four("nSizeMin") as i32, p.four("nSizeMax") as i32);
            if flags & CF_LIMITSIZE != 0 && (size < least * 10 || size > most * 10) { dialog_say(h, &format!("The size has to be between {least} and {most}.")); return 1 }
            let color = OPEN.with(h, |o| o.color).unwrap_or(0);
            tell(&p, both_wide, &a, size, kind, color);
            EndDialog(h, 1);
        }
        (2, 0) => { EndDialog(h, 0); }
        (HELP, 0) => help(h, p.long("hwndOwner"), p.at),
        // (Apply is the hook's to hear)
        (APPLY, 0) => {}
        (NAMES, 1) => { let t = in_list(h, NAMES, row(h, NAMES)); quietly(h, || paint::say(GetDlgItem(h, NAME as i32), &t)); look_again(h); }
        (SIZES, 1) => { let t = in_list(h, SIZES, row(h, SIZES)); quietly(h, || paint::say(GetDlgItem(h, SIZE as i32), &t)); look_again(h); }
        (STYLES, 1) | (STRIKE, 0) | (UNDER, 0) => look_again(h),
        (NAMES | STYLES | SIZES, 2) => { msg::post(h, WM_COMMAND, 1, 0); }
        (NAME, 0x300) => { let t = paint::said(GetDlgItem(h, NAME as i32)); let i = find_in(h, NAMES, &t, true); let i = if i >= 0 { i } else { find_in(h, NAMES, &t, false) }; quietly(h, || put_row(h, NAMES, i)); look_again(h); }
        (SIZE, 0x300) => { let t = paint::said(GetDlgItem(h, SIZE as i32)); let i = find_in(h, SIZES, t.trim(), true); quietly(h, || put_row(h, SIZES, i)); look_again(h); }
        (COLOR, 0) => {
            let c = OPEN.with(h, |o| o.color).unwrap_or(0);
            if let Some(c) = color::ask(h, c) { OPEN.with(h, |o| o.color = c); paint::again(GetDlgItem(h, COLOR as i32)); look_again(h); }
        }
        _ => return 0,
    }
    1
}
unsafe fn dialog_say(h: usize, t: &str) { say(h, t, "Font", 0x30); }
unsafe fn quietly(h: usize, f: impl FnOnce()) { OPEN.with(h, |o| o.busy = true); f(); OPEN.with(h, |o| o.busy = false); }
/// Shows a font in the fields and lists.
unsafe fn fill(h: usize, a: &Asked) {
    let flags = OPEN.with(h, |o| o.flags).unwrap_or(0);
    quietly(h, || {
        if flags & CF_NOFACESEL == 0 {
            // (one that stands for another has no row of its own: it gets one)
            if !a.name.is_empty() && find_in(h, NAMES, &a.name, true) < 0 { let t = convert::w0(&a.name); msg::send(GetDlgItem(h, NAMES as i32), 0x180, 0, t.as_ptr() as isize); }
            paint::say(GetDlgItem(h, NAME as i32), &a.name);
            put_row(h, NAMES, find_in(h, NAMES, &a.name, true));
        }
        if flags & CF_NOSTYLESEL == 0 { put_row(h, STYLES, (a.weight >= 600) as i32 * 2 + a.italic as i32); }
        if flags & CF_NOSIZESEL == 0 { let t = size_said(tenths(a, look::dpi())); paint::say(GetDlgItem(h, SIZE as i32), &t); put_row(h, SIZES, find_in(h, SIZES, &t, true)); }
        if flags & CF_EFFECTS != 0 { press(h, STRIKE, a.strike); press(h, UNDER, a.under); }
    });
    look_again(h);
}

unsafe fn choose(at: usize, two: bool) -> i32 {
    if at == 0 { return crate::shell::failed(CDERR_INITIALIZATION) }
    let p = Theirs::new(at, "CHOOSEFONTW");
    // (programs for the oldest Windows say it's shorter: nothing is after the largest size anyway)
    if p.four("lStructSize") as usize > p.size() { return crate::shell::failed(CDERR_STRUCTSIZE) }
    let f = p.four("Flags");
    if f & CF_LIMITSIZE != 0 && p.four("nSizeMax") < p.four("nSizeMin") { return crate::shell::failed(CFERR_MAXLESSTHANMIN) }
    crate::shell::failed(0);
    let lf = p.long("lpLogFont");
    let given = (f & CF_INITTOLOGFONTSTRUCT != 0 && lf != 0).then(|| if two { gdi::asked_w(lf as _) } else { gdi::asked_a(lf as _) });
    let mut a = given.unwrap_or_else(|| Asked { height: height(100, look::dpi()), weight: 400, charset: 1, name: look::ui_font().face.name.clone(), ..Asked::default() });
    if f & CF_USESTYLE != 0 { let t = p.text("lpszStyle", two); if let Some(k) = KINDS.iter().find(|k| k.0.eq_ignore_ascii_case(t.trim())) { (a.weight, a.italic) = (k.1, k.2); } }
    let s = look::scaled;
    let size = (s(560), s(if f & CF_EFFECTS != 0 { 424 } else { 350 }));
    let Some(q) = window(p.long("hwndOwner"), "Font", size, window_proc, 1, 0) else { return crate::shell::failed(CDERR_DIALOGFAILURE) };
    let h = q.h;
    let (least, most) = if f & CF_LIMITSIZE != 0 { (p.four("nSizeMin") as i32, p.four("nSizeMax") as i32) } else { (1, 999) };
    OPEN.put(h, Fonts { p, hook: Hook::new(f & CF_ENABLEHOOK != 0, p.long("lpfnHook"), two), flags: f, color: if f & CF_EFFECTS != 0 { swap(p.four("rgbColors") & 0xff_ffff) } else { 0 }, before: a.clone(), busy: true });
    let r = |x: i32, y: i32, w: i32, h: i32| Rect::new(s(x), s(y), s(x) + s(w), s(y) + s(h));
    let list = WS_TABSTOP | WS_BORDER | WS_VSCROLL | 1 | 0x40;
    label(h, "&Font", r(20, 16, 220, 20));
    let first = kid(h, "Edit", "", WS_TABSTOP | WS_GROUP | WS_BORDER | 0x80, r(20, 38, 236, 26), NAME);
    let names = kid(h, "ListBox", "", list | 2, r(20, 70, 236, 144), NAMES);
    label(h, "St&yle", r(272, 16, 120, 20));
    let styles = kid(h, "ListBox", "", list & !WS_VSCROLL | WS_GROUP, r(272, 38, 146, 176), STYLES);
    label(h, "&Size", r(434, 16, 100, 20));
    let size_field = kid(h, "Edit", "", WS_TABSTOP | WS_GROUP | WS_BORDER | 0x80, r(434, 38, 106, 26), SIZE);
    let sizes = kid(h, "ListBox", "", list, r(434, 70, 106, 144), SIZES);
    let add = |l: usize, t: &str| { let t = convert::w0(t); msg::send(l, 0x180, 0, t.as_ptr() as isize); };
    for (n, mono) in gdi::text::families() { if !n.starts_with('.') && (f & CF_FIXEDPITCHONLY == 0 || mono) { add(names, &n); } }
    for k in KINDS { add(styles, k.0); }
    for v in USUAL { if (least..=most).contains(&v) { add(sizes, &v.to_string()); } }
    if f & CF_EFFECTS != 0 {
        kid(h, "Button", "Stri&keout", WS_TABSTOP | WS_GROUP | 3, r(20, 230, 110, 24), STRIKE);
        kid(h, "Button", "&Underline", WS_TABSTOP | 3, r(20, 260, 110, 24), UNDER);
        label(h, "&Color", r(146, 234, 50, 20));
        piece(h, swatch, WS_TABSTOP, r(146, 258, 110, 28), COLOR);
    }
    piece(h, sample, 0, if f & CF_EFFECTS == 0 { r(20, 226, 520, 60) } else { r(272, 230, 268, 120) }, SAMPLE);
    let mut row = vec![("OK", 1), ("Cancel", 2)];
    if f & CF_APPLY != 0 { row.push(("&Apply", APPLY)); }
    if f & CF_SHOWHELP != 0 { row.push(("&Help", HELP)); }
    buttons(h, size, &row, 1);
    fill(h, &a);
    OPEN.with(h, |o| o.hook).unwrap_or_default().says(h, WM_INITDIALOG, first, at as isize);
    let ok = q.answer(first) == 1;
    OPEN.take(h);
    ok as i32
}

win! {
    fn ChooseFontW(p: usize) -> i32 { choose(p, true) }
    fn ChooseFontA(p: usize) -> i32 { choose(p, false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_a_height_and_back() {
        assert_eq!((height(100, 96), height(120, 96), height(100, 144)), (-13, -16, -20));
        for (h, t) in [(-16, 120), (-12, 90), (-96, 720), (-15, 115)] { assert_eq!(tenths(&Asked { height: h, ..Asked::default() }, 96), t); }
        assert_eq!((size_read("10.5"), size_read(" 12 "), size_read("x"), size_read("0"), size_said(105), size_said(120)), (Some(105), Some(120), None, None, "10.5".into(), "12".into()));
    }
}
