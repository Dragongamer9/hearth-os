//! The task dialog (TaskDialogIndirect): a box that says what it's about in one line, explains it below, and has buttons that say what they do. It can
//! show how far something is, choices, a check, and more words when they're asked for. A program can change most of it while it's there.

use super::*;
use crate::{com::long, facts::ui::*, old::back, user::{button, syslink}};

/// Reads TASKDIALOGCONFIG one part after the other: nothing is left between them, in 64 bit as in 32.
struct Reader(usize);
impl Reader {
    unsafe fn four(&mut self) -> u32 { let v = (self.0 as *const u32).read_unaligned(); self.0 += 4; v }
    unsafe fn long(&mut self) -> usize { let v = if long() == 4 { (self.0 as *const u32).read_unaligned() as usize } else { (self.0 as *const usize).read_unaligned() }; self.0 += long(); v }
    unsafe fn choices(&mut self, inst: usize) -> Vec<(i32, String)> { let (n, p) = (self.four(), self.long()); let mut r = Reader(p); (0..if p == 0 { 0 } else { n }).map(|_| (r.four() as i32, text(inst, r.long()))).collect() }
}
unsafe fn text(inst: usize, v: usize) -> String { if v != 0 && v < 65536 { res::string(inst, v as u32).map(String::from_utf16_lossy).unwrap_or_default() } else { wide(v as _) } }

/// What one page of it says. `main` and `small`: the big picture and the one beside the last line, as handles.
#[derive(Clone, Default)]
struct Page { flags: u32, usual: u32, inst: usize, title: String, main: usize, head: String, body: String, buttons: Vec<(i32, String)>, default: i32, radios: Vec<(i32, String)>, radio: i32, check: String, more: String, open_word: String, shut_word: String, small: usize, foot: String, call: usize, data: usize, width: i32 }
impl Page {
    fn has(&self, f: u32) -> bool { self.flags & f != 0 }
    /// Nothing when it says another length than Microsoft's.
    unsafe fn read(p: usize) -> Option<(Page, usize)> {
        let mut r = Reader(p);
        if p == 0 || r.four() as usize != FOURS * 4 + LONGS * long() { return None }
        let owner = r.long();
        let mut g = Page { inst: r.long(), flags: r.four(), usual: r.four(), ..Page::default() };
        let i = g.inst;
        g.title = text(i, r.long());
        g.main = icon(i, r.long(), g.has(TDF_USE_HICON_MAIN));
        g.head = text(i, r.long());
        g.body = text(i, r.long());
        g.buttons = r.choices(i);
        g.default = r.four() as i32;
        g.radios = r.choices(i);
        g.radio = r.four() as i32;
        g.check = text(i, r.long());
        g.more = text(i, r.long());
        g.open_word = text(i, r.long());
        g.shut_word = text(i, r.long());
        g.small = icon(i, r.long(), g.has(TDF_USE_HICON_FOOTER));
        g.foot = text(i, r.long());
        g.call = back(r.long());
        g.data = r.long();
        g.width = r.four() as i32;
        Some((g, owner))
    }
    /// Its buttons, the program's own first.
    fn all(&self) -> Vec<(i32, String)> {
        let mut v = self.buttons.clone();
        for (bit, id, t) in [(TDCBF_OK_BUTTON, 1, "OK"), (TDCBF_YES_BUTTON, 6, "&Yes"), (TDCBF_NO_BUTTON, 7, "&No"), (TDCBF_ABORT_BUTTON, 3, "&Abort"), (TDCBF_RETRY_BUTTON, 4, "&Retry"), (TDCBF_IGNORE_BUTTON, 5, "&Ignore"), (TDCBF_TRYAGAIN_BUTTON, 10, "&Try again"), (TDCBF_CONTINUE_BUTTON, 11, "&Continue"), (TDCBF_CANCEL_BUTTON, 2, "Cancel"), (TDCBF_CLOSE_BUTTON, 8, "C&lose"), (TDCBF_HELP_BUTTON, 9, "&Help")] { if self.usual & bit != 0 { v.push((id, t.into())); } }
        if v.is_empty() { v.push((1, "OK".into())); }
        v
    }
    fn links(&self) -> bool { self.has(TDF_USE_COMMAND_LINKS | TDF_USE_COMMAND_LINKS_NO_ICON) }
}
/// How many parts of TASKDIALOGCONFIG are four bytes long, and how many as long as an address: 160 bytes in 64 bit, 96 in 32.
const FOURS: usize = 8; const LONGS: usize = 16;
/// Windows' own pictures by their numbers, one of the program's, or a handle as it is.
unsafe fn icon(inst: usize, v: usize, handle: bool) -> usize {
    if v == 0 || handle { return v }
    let own = match v as u32 & 0xffff { _ if v > 65535 => return res::LoadIconW(inst, v as _), 0xffff => 32515usize, 0xfffe => 32513, 0xfffd => 32516, 0xfff0..=0xfffc => 32518, n => { let i = res::LoadIconW(inst, n as usize as _); return if i != 0 { i } else { res::LoadIconW(0, n as usize as _) } } };
    res::LoadIconW(0, own as _)
}

/// `open`: whether the words below are shown. `since`: from when its time counts. `to`: the choice that's picked.
struct Task { g: Page, font: usize, open: bool, since: u32, to: i32, busy: bool, ready: bool }
static OPEN: Kept<Task> = Kept::new();
const IMAGE: usize = 0x7001; const HEAD: usize = 0x7002; const BODY: usize = 0x7003; const MORE: usize = 0x7004; const BAR: usize = 0x7005; const CHECK: usize = 0x7006; const OPENER: usize = 0x7007; const FOOT: usize = 0x7008; const SMALL: usize = 0x7009;
const BUTTON: usize = 0x7100; const RADIO: usize = 0x7200;
const TIMER: usize = 0x77;

unsafe fn tell(h: usize, what: u32, a: usize, b: isize) -> i32 {
    let Some((f, data)) = OPEN.with(h, |t| (t.g.call, t.g.data)) else { return 0 };
    if f == 0 { return 0 }
    let f: extern "win64" fn(usize, u32, usize, isize, usize) -> i32 = std::mem::transmute(f);
    f(h, what, a, b, data)
}
unsafe fn part(h: usize, id: usize) -> usize { GetDlgItem(h, id as i32) }
/// A text of it: with links when the program says there are some.
unsafe fn words(h: usize, t: &str, id: usize, links: bool) -> usize { kid(h, if links { "SysLink" } else { "Static" }, t, if links { WS_TABSTOP | WS_GROUP } else { 0x80 | WS_GROUP }, Rect::default(), id) }

/// Everything that's on the page, made anew.
unsafe fn fill(h: usize) {
    let Some((g, font)) = OPEN.with(h, |t| { t.busy = true; (t.g.clone(), t.font) }) else { return };
    for k in w(h, |w| w.kids.clone()).unwrap_or_default() { crate::user::destroy(k, true); }
    let links = g.has(TDF_ENABLE_HYPERLINKS);
    if g.main != 0 { let i = kid(h, "Static", "", 3 | 0x200, Rect::default(), IMAGE); msg::send(i, 0x170, g.main, 0); }
    if !g.head.is_empty() { let k = words(h, &g.head, HEAD, false); msg::send(k, WM_SETFONT, font, 0); }
    if !g.body.is_empty() { words(h, &g.body, BODY, links); }
    if !g.more.is_empty() { words(h, &g.more, MORE, links); }
    if g.has(TDF_SHOW_PROGRESS_BAR | TDF_SHOW_MARQUEE_PROGRESS_BAR) { let k = kid(h, "msctls_progress32", "", 0, Rect::default(), BAR); if g.has(TDF_SHOW_MARQUEE_PROGRESS_BAR) { msg::send(k, 0x40a, 1, 0); } }
    let to = if g.radios.iter().any(|r| r.0 == g.radio) { g.radio } else if g.has(TDF_NO_DEFAULT_RADIO_BUTTON) { 0 } else { g.radios.first().map_or(0, |r| r.0) };
    for (i, r) in g.radios.iter().enumerate() { let k = kid(h, "Button", &r.1, 9 | if i == 0 { WS_GROUP | WS_TABSTOP } else { 0 }, Rect::default(), RADIO + i); if r.0 == to { msg::send(k, 0xf1, 1, 0); } }
    let all = g.all();
    let first = all.iter().position(|b| b.0 == g.default).unwrap_or(0);
    for (i, b) in all.iter().enumerate() {
        let big = g.links() && i < g.buttons.len();
        let (name, note) = if big { b.1.split_once('\n').unwrap_or((&b.1, "")) } else { (b.1.as_str(), "") };
        let k = kid(h, "Button", name, WS_TABSTOP | if i == 0 { WS_GROUP } else { 0 } | match (big, i == first) { (true, true) => 15, (true, false) => 14, (false, true) => 1, _ => 0 }, Rect::default(), BUTTON + i);
        if big { let n = convert::w0(note); msg::send(k, 0x1609, 0, n.as_ptr() as isize); }
    }
    ALL.with(h, |d| d.default = (BUTTON + first) as u32);
    if !g.more.is_empty() { piece(h, opener, WS_TABSTOP | WS_GROUP, Rect::default(), OPENER); }
    if !g.check.is_empty() { let k = kid(h, "Button", &g.check, 3 | WS_TABSTOP | WS_GROUP | 0x2000, Rect::default(), CHECK); if g.has(TDF_VERIFICATION_FLAG_CHECKED) { msg::send(k, 0xf1, 1, 0); } }
    if !g.foot.is_empty() { if g.small != 0 { piece(h, small, 0, Rect::default(), SMALL); } words(h, &g.foot, FOOT, links); }
    OPEN.with(h, |t| { t.to = to; t.open = g.has(TDF_EXPANDED_BY_DEFAULT); t.busy = false; });
    crate::user::convert::SetWindowTextW(h, convert::w0(&if g.title.is_empty() { crate::user::res::called() } else { g.title.clone() }).as_ptr());
    place(h);
    w(h, |w| w.last_focus = 0);
}
/// Puts everything where it belongs, and makes the window as big as that needs.
unsafe fn place(h: usize) {
    let Some((g, font, open)) = OPEN.with(h, |t| (t.g.clone(), t.font, t.open)) else { return };
    let (s, f, big) = (look::scaled, label_font(), gdi::font(font));
    let all = g.all();
    let size_of_text = |t: &str, f: &Font, wd: i32, links: bool| if links { syslink::read(t).size(f, wd) } else { let l = paint::lines(f, t, wd, true); (l.iter().map(|l| f.width(&crate::win::w(l))).max().unwrap_or(0), l.len() as i32 * f.height()) };
    let links = g.has(TDF_ENABLE_HYPERLINKS);
    // the row of ordinary buttons, and what stands left of it
    let row: Vec<(usize, i32)> = all.iter().enumerate().filter(|(i, _)| !(g.links() && *i < g.buttons.len())).map(|(i, b)| (i, (wide_of(&f, &b.1) + s(36)).max(s(88)))).collect();
    let row_wide = row.iter().map(|b| b.1 + s(10)).sum::<i32>();
    let opener_word = if open { if g.open_word.is_empty() { "Hide details" } else { &g.open_word } } else if g.shut_word.is_empty() { if g.open_word.is_empty() { "See details" } else { &g.open_word } } else { &g.shut_word };
    let left_wide = (if g.more.is_empty() { 0 } else { wide_of(&f, opener_word) + s(34) }).max(if g.check.is_empty() { 0 } else { wide_of(&f, &g.check).min(s(260)) + s(26) });
    let edge = s(24);
    let x = edge + if g.main != 0 { s(48) } else { 0 };
    // how wide: as the program says, or as its words need, between a narrow one and a wide one
    let most = (look::screen().0 - s(80)).min(s(620));
    let wide = if g.width > 0 { across(g.width, units(&f)) } else {
        let need = size_of_text(&g.head, &big, s(440), false).0.max(size_of_text(&g.body, &f, if g.body.chars().count() > 400 { s(480) } else { s(380) }, links).0);
        (x + need + edge).max(s(400))
    }.max(row_wide + left_wide + 2 * edge).min(most.max(row_wide + 2 * edge));
    let inner = wide - x - edge;
    let mut y = s(22);
    let put = |id: usize, r: Rect, seen: bool| { let k = part(h, id); if k != 0 { crate::user::place(k, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); if w(k, |w| w.is(WS_VISIBLE)) != Some(seen) { crate::user::show(k, if seen { 8 } else { 0 }); } } };
    if g.main != 0 { put(IMAGE, Rect::new(edge, y, edge + s(32), y + s(32)), true); }
    let mut any = false;
    if !g.head.is_empty() { let n = size_of_text(&g.head, &big, inner, false).1; let top = if g.body.is_empty() && g.main != 0 { y + (s(32) - n).max(0) / 2 } else { y }; put(HEAD, Rect::new(x, top, x + inner, top + n), true); y = top + n; any = true; }
    let more_inside = !g.more.is_empty() && !g.has(TDF_EXPAND_FOOTER_AREA);
    for (id, t, on) in [(BODY, &g.body, !g.body.is_empty()), (MORE, &g.more, more_inside && open)] { if on { if any { y += s(10); } let n = size_of_text(t, &f, inner, links).1; put(id, Rect::new(x, y, x + inner, y + n), true); y += n; any = true; } else if id == MORE && more_inside { put(MORE, Rect::new(x, y, x + inner, y), false); } }
    if g.main != 0 { y = y.max(s(22) + s(32)); }
    if part(h, BAR) != 0 { y += s(14); put(BAR, Rect::new(x, y, x + inner, y + s(12)), true); y += s(12); }
    if !g.radios.is_empty() { y += s(14); for (i, r) in g.radios.iter().enumerate() { let n = size_of_text(&paint::amp(&r.1).0, &f, inner - s(22), false).1 + s(8); put(RADIO + i, Rect::new(x, y, x + inner, y + n), true); w(part(h, RADIO + i), |w| w.style |= 0x2000); y += n; } }
    if g.links() && !g.buttons.is_empty() {
        y += s(14);
        for (i, b) in g.buttons.iter().enumerate() { let (name, note) = b.1.split_once('\n').unwrap_or((&b.1, "")); let n = button::command_height(&f, &paint::amp(name).0, note, inner); put(BUTTON + i, Rect::new(x, y, x + inner, y + n), true); y += n + s(8); }
        y -= s(8);
    }
    y += s(22);
    // the strip at the bottom: more words and the check on the left, the buttons on the right
    let check_high = if g.check.is_empty() { 0 } else { size_of_text(&paint::amp(&g.check).0, &f, (wide - 2 * edge - row_wide - s(22)).max(s(120)), false).1.max(s(20)) };
    let left_high = check_high + if g.more.is_empty() { 0 } else { s(24) + if check_high > 0 { s(6) } else { 0 } };
    let strip = left_high.max(if row.is_empty() { 0 } else { s(32) });
    if strip > 0 {
        let mut ly = y + (strip - left_high) / 2;
        if !g.more.is_empty() { put(OPENER, Rect::new(edge - s(4), ly, edge - s(4) + wide_of(&f, opener_word) + s(34), ly + s(24)), true); ly += s(30); }
        if check_high > 0 { put(CHECK, Rect::new(edge, ly, (edge + s(24) + wide_of(&f, &g.check)).min(wide - edge - row_wide), ly + check_high), true); }
        let mut bx = wide - edge - row_wide + s(10);
        for (i, n) in &row { put(BUTTON + i, Rect::new(bx, y + (strip - s(32)) / 2, bx + n, y + (strip + s(32)) / 2), true); bx += n + s(10); }
        y += strip + s(20);
    }
    let line = (!g.foot.is_empty() || !g.more.is_empty() && g.has(TDF_EXPAND_FOOTER_AREA) && open).then_some(y);
    if line.is_some() { y += s(14); }
    if !g.foot.is_empty() {
        let fx = edge + if g.small != 0 { s(24) } else { 0 };
        let n = size_of_text(&g.foot, &f, wide - fx - edge, links).1;
        put(SMALL, Rect::new(edge, y + (f.height() - s(16)) / 2, edge + s(16), y + (f.height() - s(16)) / 2 + s(16)), true);
        put(FOOT, Rect::new(fx, y, wide - edge, y + n), true);
        y += n + s(14);
    }
    if !g.more.is_empty() && g.has(TDF_EXPAND_FOOTER_AREA) { let n = size_of_text(&g.more, &f, wide - 2 * edge, links).1; put(MORE, Rect::new(edge, y, wide - edge, y + n), open); if open { y += n + s(14); } }
    LINES.with(h, |l| *l = line.unwrap_or(-1));
    // it grows downwards, and stays on the screen
    let (fr, r) = (w(h, |w| crate::user::frame(w.style, w.ex, false)).unwrap_or_default(), crate::user::rect_of(h));
    let (fw, fh, wa) = (wide + fr.l + fr.r, y + fr.t + fr.b, look::work());
    let shown = OPEN.with(h, |t| t.ready) == Some(true);
    let (nx, ny) = if shown { (r.l, r.t) } else { (r.l + (r.w() - fw) / 2, r.t + (r.h() - fh) / 2) };
    crate::user::place(h, 0, nx.min(wa.r - fw).max(wa.l), ny.min(wa.b - fh).max(wa.t), fw, fh, SWP_NOZORDER | SWP_NOACTIVATE);
    paint::spoil(h, None, true);
}
/// Where the thin line above the last part is.
static LINES: Kept<i32> = Kept::new();

/// What opens and shuts the words below.
unsafe fn opener(k: usize, m: u32, a: usize, _b: isize) -> Option<isize> {
    let h = parent_of(k);
    Some(match m {
        WM_PAINT => {
            let Some((open, a, b)) = OPEN.with(h, |t| (t.open, t.g.open_word.clone(), t.g.shut_word.clone())) else { return None };
            let t = if open { if a.is_empty() { "Hide details".into() } else { a } } else if b.is_empty() { if a.is_empty() { "See details".into() } else { a } } else { b };
            drawn(k, |d, s, r| {
                let l = look::look();
                let z = look::scaled(20);
                look::chevron(s, Rect::new(r.l + look::scaled(2), r.t, r.l + look::scaled(2) + z, r.b), if open { 1 } else { 0 }, l.text);
                gdi::SetTextColor(d, gdi::draw::swap(l.text));
                paint::text_in(d, &t, &mut Rect::new(r.l + look::scaled(26), r.t, r.r, r.b), 0x24);
                if has_keys(k) { marked(s, r, look::fine(6.0)); }
            });
            0
        }
        WM_GETDLGCODE => DLGC_BUTTON as isize,
        WM_LBUTTONDOWN | 0xf5 => { if m != 0xf5 { input::focus(k); } turn(h); 0 }
        WM_KEYUP if a as u32 == VK_SPACE => { turn(h); 0 }
        _ => return None,
    })
}
unsafe fn turn(h: usize) { let on = OPEN.with(h, |t| { t.open = !t.open; t.open }).unwrap_or(false); place(h); tell(h, TDN_EXPANDO_BUTTON_CLICKED, on as usize, 0); }
unsafe fn small(k: usize, m: u32, _a: usize, _b: isize) -> Option<isize> {
    if m != WM_PAINT { return None }
    let i = OPEN.with(parent_of(k), |t| t.g.small).unwrap_or(0);
    drawn(k, |_, s, r| res::draw_icon(s, i, r));
    Some(0)
}

/// A button was pressed: the program may say that it stays open.
unsafe fn chosen(h: usize, id: i32) { if tell(h, TDN_BUTTON_CLICKED, id as usize, 0) == 0 && exists(h) { EndDialog(h, id as isize); } }
unsafe fn change(h: usize, what: usize, t: String) {
    let known = OPEN.with(h, |x| { let g = &mut x.g; let to = match what as u32 { TDE_CONTENT => &mut g.body, TDE_EXPANDED_INFORMATION => &mut g.more, TDE_FOOTER => &mut g.foot, TDE_MAIN_INSTRUCTION => &mut g.head, _ => return false }; let had = !to.is_empty(); *to = t.clone(); had }) == Some(true);
    let k = part(h, [BODY, MORE, FOOT, HEAD][what & 3]);
    // (what was empty has nothing on the page yet)
    if known && k != 0 { paint::say(k, &t); }
}
unsafe extern "win64" fn window_proc(h: usize, m: u32, a: usize, b: isize) -> isize {
    if !OPEN.has(h) { return 0 }
    let button = |id: i32| OPEN.with(h, |t| t.g.all().iter().position(|b| b.0 == id)).flatten().map(|i| part(h, BUTTON + i));
    let radio = |id: i32| OPEN.with(h, |t| t.g.radios.iter().position(|b| b.0 == id)).flatten().map(|i| part(h, RADIO + i));
    let bar = |m: u32, a: usize, b: isize| { let k = part(h, BAR); if k != 0 { msg::send(k, m, a, b) } else { 0 } };
    let gives = |v: isize| { set_room(h, RESULT, v as usize); 1 };
    match m {
        WM_COMMAND => {
            if OPEN.with(h, |t| t.busy) != Some(false) { return 1 }
            let (id, code) = (a & 0xffff, a >> 16);
            if code != 0 { return 0 }
            match id {
                // (Esc, and the cross of its title bar)
                2 => { if button(2).is_some() || OPEN.with(h, |t| t.g.has(TDF_ALLOW_DIALOG_CANCELLATION)) == Some(true) { chosen(h, 2); } }
                CHECK => { let on = pressed(h, CHECK); tell(h, TDN_VERIFICATION_CLICKED, on as usize, 0); }
                n if (BUTTON..BUTTON + 256).contains(&n) => if let Some(b) = OPEN.with(h, |t| t.g.all().get(n - BUTTON).map(|b| b.0)).flatten() { chosen(h, b); },
                n if (RADIO..RADIO + 256).contains(&n) => if let Some(b) = OPEN.with(h, |t| { let b = t.g.radios.get(n - RADIO).map(|b| b.0); if let Some(b) = b { t.to = b; } b }).flatten() { tell(h, TDN_RADIO_BUTTON_CLICKED, b as usize, 0); },
                _ => return 0,
            }
            1
        }
        WM_NOTIFY => {
            let (from, code) = (*(b as *const usize), *((b + 16) as *const u32));
            if !crate::user::class_is(from, "SysLink") || !matches!(code, NM_CLICK | NM_RETURN) { return 0 }
            // (where the link goes is what the program is told)
            let to = crate::com::Low::text(&wide((b + 24 + 112) as *const u16));
            tell(h, TDN_HYPERLINK_CLICKED, 0, to.at() as isize);
            1
        }
        WM_TIMER if a == TIMER => { let n = OPEN.with(h, |t| msg::now().wrapping_sub(t.since)).unwrap_or(0); if tell(h, TDN_TIMER, n as usize, 0) != 0 { OPEN.with(h, |t| t.since = msg::now()); } 1 }
        WM_HELP => { tell(h, TDN_HELP, 0, 0); 1 }
        WM_ERASEBKGND => {
            let mut r = crate::user::size_of(h, false);
            gdi::FillRect(a, &r, gdi::color_brush(15));
            if let (Some(y), Some(d)) = (LINES.with(h, |l| *l).filter(|y| *y >= 0), gdi::dc(a)) { r = Rect::new(0, y, r.r, y + look::scaled(1).max(1)); d.surf().solid(r, look::look().line); }
            1
        }
        WM_COPY => { let t = OPEN.with(h, |t| [&t.g.title, &t.g.head, &t.g.body, &t.g.more].iter().filter(|t| !t.is_empty()).map(|t| syslink::read(t).plain()).collect::<Vec<_>>().join("\r\n\r\n")).unwrap_or_default(); crate::user::clip::put_text(h, &crate::win::w(&t)); 1 }
        TDM_CLICK_BUTTON => { chosen(h, a as i32); 1 }
        TDM_CLICK_RADIO_BUTTON => { if let Some(k) = radio(a as i32) { click(k); } 1 }
        TDM_CLICK_VERIFICATION => { press(h, CHECK, a != 0); if b != 0 { let k = part(h, CHECK); if k != 0 { input::focus(k); } } 1 }
        TDM_ENABLE_BUTTON => { if let Some(k) = button(a as i32) { input::EnableWindow(k, (b != 0) as i32); } 1 }
        TDM_ENABLE_RADIO_BUTTON => { if let Some(k) = radio(a as i32) { input::EnableWindow(k, (b != 0) as i32); } 1 }
        TDM_SET_MARQUEE_PROGRESS_BAR => { bar(0x40a, a, 30); 1 }
        TDM_SET_PROGRESS_BAR_MARQUEE => { bar(0x40a, a, b); 1 }
        TDM_SET_PROGRESS_BAR_STATE => gives(bar(0x410, a, 0)),
        TDM_SET_PROGRESS_BAR_RANGE => gives(bar(0x401, 0, b)),
        TDM_SET_PROGRESS_BAR_POS => gives(bar(0x402, a, 0)),
        TDM_SET_ELEMENT_TEXT | TDM_UPDATE_ELEMENT_TEXT => {
            let inst = OPEN.with(h, |t| t.g.inst).unwrap_or(0);
            change(h, a, text(inst, b as usize));
            // (the one leaves everything where it is)
            if m == TDM_SET_ELEMENT_TEXT { place(h); }
            1
        }
        TDM_UPDATE_ICON => {
            let Some((inst, f)) = OPEN.with(h, |t| (t.g.inst, t.g.flags)) else { return 1 };
            let main = a == 0;
            let i = icon(inst, b as usize, f & if main { TDF_USE_HICON_MAIN } else { TDF_USE_HICON_FOOTER } != 0);
            OPEN.with(h, |t| *if main { &mut t.g.main } else { &mut t.g.small } = i);
            let k = part(h, if main { IMAGE } else { SMALL });
            if k != 0 { if main { msg::send(k, 0x170, i, 0); } else { paint::again(k); } }
            1
        }
        TDM_SET_BUTTON_ELEVATION_REQUIRED_STATE => { if let Some(k) = button(a as i32) { msg::send(k, 0x160c, 0, b); } 1 }
        TDM_NAVIGATE_PAGE => {
            let Some((g, _)) = Page::read(b as usize) else { return gives(WRONG as isize) };
            msg::KillTimer(h, TIMER);
            OPEN.with(h, |t| { t.g = g; t.since = msg::now(); });
            fill(h);
            begin(h);
            tell(h, TDN_NAVIGATED, 0, 0);
            1
        }
        _ => 0,
    }
}
const WRONG: i32 = 0x8007_0057u32 as i32;
/// The keys on the button that Enter presses, and its clock if the program wants one.
unsafe fn begin(h: usize) -> usize {
    if OPEN.with(h, |t| t.g.has(TDF_CALLBACK_TIMER)) == Some(true) { msg::SetTimer(h, TIMER, 200, 0); }
    let first = GetDlgItem(h, ALL.with(h, |d| d.default).unwrap_or(0) as i32);
    if w(h, |w| w.is(WS_VISIBLE)) == Some(true) { input::focus(first); } else { w(h, |w| w.last_focus = first); }
    first
}

unsafe fn run(g: Page, owner: usize, button: *mut i32, radio: *mut i32, check: *mut i32) -> i32 {
    let small = if g.has(TDF_CAN_BE_MINIMIZED) { WS_MINIMIZEBOX } else { 0 };
    // (without a desktop it's said where there's something to read it)
    if !desk::there() { let t = [&g.head, &g.body].iter().filter(|t| !t.is_empty()).map(|t| syslink::read(t).plain()).collect::<Vec<_>>().join("\n"); say(0, &t, &g.title, 0); if !button.is_null() { *button = g.all().iter().find(|b| b.0 == g.default).map_or(g.all()[0].0, |b| b.0); } return 0 }
    let Some(q) = window(owner, &g.title, (look::scaled(400), look::scaled(160)), window_proc, 1, small) else { return 0x8007_000eu32 as i32 };
    let h = q.h;
    let font = gdi::make_font(Asked { height: -look::scaled(17), weight: 600, charset: 1, name: "Segoe UI".into(), ..Asked::default() });
    LINES.put(h, -1);
    OPEN.put(h, Task { g, font, open: false, since: msg::now(), to: 0, busy: true, ready: false });
    fill(h);
    tell(h, TDN_DIALOG_CONSTRUCTED, 0, 0);
    let first = begin(h);
    tell(h, TDN_CREATED, 0, 0);
    OPEN.with(h, |t| t.ready = true);
    let (parent, on) = (q.parent, q.on);
    if !exists(h) { OPEN.take(h); return WRONG }
    w(h, |w| w.last_focus = first);
    if !seen_or_ended(h) { crate::user::show(h, 5); pick_up(h, first); }
    msg::until(|m| is_for(h, m), &|| !exists(h) || ALL.with(h, |d| d.end.is_some()) != Some(false));
    // (what's picked is asked before its window is gone)
    let (to, checked) = (OPEN.with(h, |t| t.to).unwrap_or(0), exists(h) && pressed(h, CHECK));
    tell(h, TDN_DESTROYED, 0, 0);
    let r = wait_for(h, parent, on) as i32;
    OPEN.take(h);
    LINES.take(h);
    gdi::DeleteObject(font);
    for (p, v) in [(button, r), (radio, to), (check, checked as i32)] { if !p.is_null() { *p = v; } }
    0
}

win! {
    fn TaskDialogIndirect(p: usize, button: *mut i32, radio: *mut i32, check: *mut i32) -> i32 { let Some((g, owner)) = Page::read(p) else { return WRONG }; run(g, owner, button, radio, check) }
    fn TaskDialog(owner: usize, inst: usize, title: *const u16, head: *const u16, body: *const u16, buttons: u32, picture: *const u16, button: *mut i32) -> i32 {
        let t = |p: *const u16| text(inst, p as usize);
        run(Page { usual: buttons, inst, title: t(title), head: t(head), body: t(body), main: icon(inst, picture as usize, false), flags: TDF_ALLOW_DIALOG_CANCELLATION * (buttons & TDCBF_CANCEL_BUTTON != 0) as u32, ..Page::default() }, owner, button, std::ptr::null_mut(), std::ptr::null_mut())
    }
}
