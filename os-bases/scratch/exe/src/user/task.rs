//! The newer box that says or asks something (TaskDialog): a headline, text with links, answers with words of their own, choices, a bar that fills, more to
//! read for who wants it. It looks like the desktop's own questions.

use super::*;
use crate::{com::{long, word, Hr, ARGUMENT, OK}, old::back, user::link};

const LINKS: u32 = 1; const OWN_ICON: u32 = 2; const OWN_SMALL: u32 = 4; const MAY_CLOSE: u32 = 8; const BIG: u32 = 0x10; const BIG_PLAIN: u32 = 0x20; const BELOW: u32 = 0x40; const OPEN: u32 = 0x80; const TICKED: u32 = 0x100;
const BAR: u32 = 0x200; const RUNS: u32 = 0x400; const TIMER: u32 = 0x800; const NO_CHOICE: u32 = 0x4000;
const TICK: usize = 0x3040; const MORE: usize = 0x3041; const PROGRESS: usize = 0x3042; const TEXTS: [usize; 4] = [0x3043, 0x3044, 0x3045, 0x3046];
const ICON: usize = 0x3047; const SMALL: usize = 0x3048; const CHOICE: usize = 0x3100;

/// What a program said (TASKDIALOGCONFIG, packed: its parts are 4 bytes or an address, one right after the other).
struct Asked { owner: usize, flags: u32, inst: usize, title: String, icon: usize, texts: [String; 4], tick: String, labels: [String; 2], small: usize, buttons: Vec<(i32, String)>, default: i32, choices: Vec<(i32, String)>, choice: i32, call: usize, with: usize, wide: i32 }
struct Task { a: Asked, open: bool, ticked: bool, choice: i32, fonts: [usize; 2], marked: std::time::Instant, over: bool }
static ALL_TASKS: Kept<Task> = Kept::new();

unsafe fn text(inst: usize, v: usize) -> String { if v != 0 && v < 65536 { res::string(inst, v as u32).map(String::from_utf16_lossy).unwrap_or_default() } else { wide(v as _) } }
struct Packed(usize);
impl Packed {
    unsafe fn four(&mut self) -> u32 { let v = (self.0 as *const u32).read_unaligned(); self.0 += 4; v }
    unsafe fn long(&mut self) -> usize { let v = if long() == 4 { (self.0 as *const u32).read_unaligned() as usize } else { (self.0 as *const usize).read_unaligned() }; self.0 += long(); v }
}
const COMMON: [(u32, i32, &str); 6] = [(1, 1, "OK"), (2, 6, "&Yes"), (4, 7, "&No"), (16, 4, "&Retry"), (8, 2, "Cancel"), (32, 8, "&Close")];
fn common(f: u32) -> Vec<(i32, String)> { COMMON.iter().filter(|c| f & c.0 != 0).map(|c| (c.1, c.2.to_string())).collect() }
unsafe fn read(p: usize) -> Asked {
    let mut r = Packed(p);
    r.four();
    let (owner, inst, flags, std) = (r.long(), r.long(), r.four(), r.four());
    let list = |n: u32, at: usize| (0..n as usize).map(|i| { let mut b = Packed(at + i * (4 + long())); let id = b.four() as i32; (id, unsafe { text(inst, b.long()) }) }).collect::<Vec<_>>();
    let (title, icon) = (text(inst, r.long()), r.long());
    let (head, body) = (text(inst, r.long()), text(inst, r.long()));
    let (n, at, default) = (r.four(), r.long(), r.four() as i32);
    let mut buttons = if n > 0 && at != 0 { list(n, at) } else { Vec::new() };
    let (n, at, choice) = (r.four(), r.long(), r.four() as i32);
    let choices = if n > 0 && at != 0 { list(n, at) } else { Vec::new() };
    let (tick, more, less_label, more_label) = (text(inst, r.long()), text(inst, r.long()), text(inst, r.long()), text(inst, r.long()));
    let (small, foot, call, with, wide) = (r.long(), text(inst, r.long()), r.long(), r.long(), r.four() as i32);
    buttons.extend(common(std));
    if buttons.is_empty() { buttons.push((1, "OK".into())); }
    Asked { owner, flags, inst, title, icon, texts: [head, body, more, foot], tick, labels: [if more_label.is_empty() { "See details".into() } else { more_label }, if less_label.is_empty() { "Hide details".into() } else { less_label }], small, buttons, default, choices, choice, call, with, wide }
}
/// An icon of Windows' by its number, or the program's.
unsafe fn icon(inst: usize, v: usize, own: bool) -> usize {
    if own || v == 0 { return v }
    let std = match v & 0xffff { 65535 => 32515u16, 65534 => 32513, 65533 => 32516, 65532 | 65531 | 65530..=65531 => 32518, _ => 0 };
    if v < 65536 && std != 0 { res::LoadIconW(0, std as usize as _) } else { res::LoadIconW(inst, v as _) }
}

/// Tells the program. Gives what it said.
unsafe fn tell(h: usize, what: u32, a: usize, b: isize) -> Hr {
    let Some((f, with)) = ALL_TASKS.with(h, |t| (t.a.call, t.a.with)) else { return OK };
    if f == 0 { return OK }
    let f: extern "win64" fn(usize, u32, usize, isize, usize) -> Hr = std::mem::transmute(back(f));
    f(h, what, a, b, with)
}
unsafe fn kid(h: usize, class: &str, t: &str, style: u32, id: usize, font: usize) -> usize {
    let k = super::super::create(Create { ex: WS_EX_NOPARENTNOTIFY, class: Named::Text(class.into()), text: crate::win::w(t), style: style | WS_CHILD | WS_VISIBLE, x: 0, y: 0, w: 1, h: 1, parent: h, menu: id, inst: 0, with: 0 });
    msg::send(k, WM_SETFONT, font, 0);
    k
}
fn words(t: &str) -> String { t.replace("\r\n", "\n") }
fn shown(h: usize, id: usize) -> usize { unsafe { GetDlgItem(h, id as i32) } }

/// Puts everything where it belongs, and makes the window as big as that.
unsafe fn settle(h: usize) {
    let Some((texts, flags, buttons, choices, open, fonts, icon, small, tick, more, wide)) = ALL_TASKS.with(h, |t| (t.a.texts.clone(), t.a.flags, t.a.buttons.clone(), t.a.choices.clone(), t.open, t.fonts, t.a.icon != 0, t.a.small != 0, !t.a.tick.is_empty(), !t.a.texts[2].is_empty(), t.a.wide)) else { return };
    let s = look::scaled;
    let font = gdi::font(fonts[1]);
    let (left, pad) = (s(24) + if icon { s(48) } else { 0 }, s(24));
    let width = |t: &str| font.width(&crate::win::w(&paint::amp(t).0));
    let big = flags & (BIG | BIG_PLAIN) != 0;
    let row: Vec<(i32, i32)> = buttons.iter().filter(|b| !big || COMMON.iter().any(|c| c.1 == b.0 && paint::amp(c.2).0 == paint::amp(&b.1).0)).map(|b| (b.0, (width(&b.1) + s(36)).max(s(80)))).collect();
    let below = (if tick { s(200) } else { 0 }) + (if more { s(130) } else { 0 });
    let need = row.iter().map(|b| b.1 + s(10)).sum::<i32>() + pad * 2 + below;
    let longest = texts.iter().enumerate().map(|(i, t)| { let f = gdi::font(fonts[(i != 0) as usize]); link::plain(&words(t)).lines().map(|l| f.width(&crate::win::w(l))).max().unwrap_or(0) }).max().unwrap_or(0);
    let cw = if wide > 0 { super::across(wide, super::units(&font)) } else { (longest + left + pad).clamp(s(360), s(520)) }.max(need).min(look::screen().0 - s(40));
    let inner = cw - left - pad;
    let put = |id: usize, r: Rect| { let k = shown(h, id); if k != 0 { crate::user::place(k, 0, r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); } };
    let mut y = s(22);
    put(ICON, Rect::new(s(24), y, s(56), y + s(32)));
    let mut say = |i: usize, y: &mut i32, gap: i32| if !texts[i].is_empty() { let n = link::height(&words(&texts[i]), fonts[(i != 0) as usize], inner); put(TEXTS[i], Rect::new(left, *y, left + inner, *y + n)); *y += n + gap; };
    say(0, &mut y, s(10));
    say(1, &mut y, s(14));
    if open && flags & BELOW == 0 { say(2, &mut y, s(14)); }
    y = y.max(s(22) + if icon { s(32) + s(14) } else { 0 });
    if flags & (BAR | RUNS) != 0 { put(PROGRESS, Rect::new(left, y, left + inner, y + s(16))); y += s(16) + s(14); }
    for (i, _) in choices.iter().enumerate() { let n = font.height() + s(8); put(CHOICE + i, Rect::new(left, y, left + inner, y + n)); y += n + s(2); }
    if !choices.is_empty() { y += s(10); }
    if big { for (id, t) in buttons.iter().filter(|b| !row.iter().any(|r| r.0 == b.0)) { let n = font.height() * words(t).lines().count().max(1) as i32 + s(18); put(*id as usize & 0xffff, Rect::new(left, y, left + inner, y + n)); y += n + s(8); } y += s(6); }
    y += s(6);
    let mut x = cw - pad - row.iter().map(|b| b.1).sum::<i32>() - s(10) * (row.len() as i32 - 1).max(0);
    for (id, n) in &row { put(*id as usize & 0xffff, Rect::new(x, y, x + n, y + s(32))); x += n + s(10); }
    let mut x = pad;
    if more { let n = ALL_TASKS.with(h, |t| width(&t.a.labels[0]).max(width(&t.a.labels[1]))).unwrap_or(0) + s(28); put(MORE, Rect::new(x, y, x + n, y + s(32))); x += n + s(14); }
    if tick { put(TICK, Rect::new(x, y, (x + width(&paint::said(shown(h, TICK))) + s(30)).min(cw - pad), y + s(32))); }
    if !row.is_empty() || more || tick { y += s(32); }
    if !texts[3].is_empty() || open && flags & BELOW != 0 {
        y += s(16);
        let l = pad + if small { s(26) } else { 0 };
        put(SMALL, Rect::new(pad, y, pad + s(16), y + s(16)));
        for i in [3, 2] { if texts[i].is_empty() || i == 2 && !(open && flags & BELOW != 0) { continue } let n = link::height(&words(&texts[i]), fonts[1], cw - l - pad); put(TEXTS[i], Rect::new(l, y, cw - pad, y + n)); y += n + s(6); }
    }
    y += s(20);
    let k = shown(h, TEXTS[2]);
    if k != 0 { crate::user::show(k, if open { 8 } else { 0 }); }
    let Some((r, style)) = w(h, |w| (w.rect, w.style)) else { return };
    let f = crate::user::frame(style, 0, false);
    crate::user::place(h, 0, r.l, r.t, cw + f.l + f.r, y + f.t + f.b, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
    paint::spoil(h, None, true);
}
/// Everything that's in it, made anew: at the beginning, and when a program turns to another page.
unsafe fn fill(h: usize) {
    for k in w(h, |w| w.kids.clone()).unwrap_or_default() { crate::user::destroy(k, true); }
    let Some((a_icon, small, texts, flags, tick, ticked, open, choices, choice, buttons, default, fonts, inst, label)) = ALL_TASKS.with(h, |t| (t.a.icon, t.a.small, t.a.texts.clone(), t.a.flags, t.a.tick.clone(), t.ticked, t.open, t.a.choices.clone(), t.choice, t.a.buttons.clone(), t.a.default, t.fonts, t.a.inst, t.a.labels[t.open as usize].clone())) else { return };
    let i = icon(inst, a_icon, flags & OWN_ICON != 0);
    if i != 0 { let k = kid(h, "Static", "", 0x43, ICON, fonts[1]); msg::send(k, 0x170, i, 0); } else { ALL_TASKS.with(h, |t| t.a.icon = 0); }
    let i = icon(inst, small, flags & OWN_SMALL != 0);
    if i != 0 && !texts[3].is_empty() { let k = kid(h, "Static", "", 0x43, SMALL, fonts[1]); msg::send(k, 0x170, res::at_size(i, look::scaled(16)).map_or(i, |p| res::from_bits(p.bits)), 0); } else { ALL_TASKS.with(h, |t| t.a.small = 0); }
    for (k, t) in texts.iter().enumerate() { if !t.is_empty() { let t = words(t); let t = if flags & LINKS != 0 { t } else { t.replace('<', "\u{2039}").replace('>', "\u{203a}") }; kid(h, "SysLink", &t, if t.contains("<a") || t.contains("<A") { WS_TABSTOP } else { 0 }, TEXTS[k], fonts[(k != 0) as usize]); } }
    if flags & (BAR | RUNS) != 0 { let k = kid(h, "msctls_progress32", "", if flags & RUNS != 0 { 8 } else { 0 }, PROGRESS, fonts[1]); if flags & RUNS != 0 { msg::send(k, 0x40a, 1, 30); } }
    for (i, c) in choices.iter().enumerate() { let k = kid(h, "Button", &c.1, 9 | if i == 0 { WS_GROUP | WS_TABSTOP } else { 0 }, CHOICE + i, fonts[1]); if c.0 == choice { msg::send(k, 0xf1, 1, 0); } }
    let first = if buttons.iter().any(|b| b.0 == default) { default } else { buttons[0].0 };
    let big = flags & (BIG | BIG_PLAIN) != 0;
    for (n, (id, t)) in buttons.iter().enumerate() { kid(h, "Button", &words(t), WS_TABSTOP | if n == 0 { WS_GROUP } else { 0 } | (*id == first) as u32 | if big && !COMMON.iter().any(|c| c.1 == *id) { 0x2100 } else { 0 }, *id as usize & 0xffff, fonts[1]); }
    if !texts[2].is_empty() { kid(h, "Button", &label, WS_TABSTOP | WS_GROUP, MORE, fonts[1]); }
    if !tick.is_empty() { let k = kid(h, "Button", &tick, 3 | WS_TABSTOP | WS_GROUP, TICK, fonts[1]); msg::send(k, 0xf1, ticked as usize, 0); }
    let _ = open;
    super::ALL.with(h, |d| d.default = first as u32);
    settle(h);
    let b = shown(h, first as usize & 0xffff);
    w(h, |w| w.last_focus = b);
}

unsafe fn end(h: usize, id: i32) { if tell(h, 2, id as usize, 0) == OK { ALL_TASKS.with(h, |t| t.over = true); EndDialog(h, id as isize); } }
unsafe extern "win64" fn answer(h: usize, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_COMMAND if a >> 16 == 0 => {
            let id = a & 0xffff;
            match id {
                TICK => { let on = IsDlgButtonChecked(h, TICK as i32) != 0; ALL_TASKS.with(h, |t| t.ticked = on); tell(h, 8, on as usize, 0); }
                MORE => { let (open, t) = ALL_TASKS.with(h, |t| { t.open = !t.open; (t.open, t.a.labels[t.open as usize].clone()) }).unwrap_or_default(); paint::say(shown(h, MORE), &t); settle(h); tell(h, 10, open as usize, 0); }
                _ if (CHOICE..CHOICE + 256).contains(&id) => { let c = ALL_TASKS.with(h, |t| { let c = t.a.choices.get(id - CHOICE).map(|c| c.0); if let Some(c) = c { t.choice = c; } c }).flatten(); if let Some(c) = c { tell(h, 6, c as usize, 0); } }
                // (Esc and the cross: only where that means something)
                2 if shown(h, 2) == 0 => { let (may, only) = ALL_TASKS.with(h, |t| (t.a.flags & MAY_CLOSE != 0, if t.a.buttons.len() == 1 { Some(t.a.buttons[0].0) } else { None })).unwrap_or_default(); if may { end(h, 2); } else if let Some(o) = only { end(h, o); } }
                _ => { let id = ALL_TASKS.with(h, |t| t.a.buttons.iter().find(|x| x.0 as usize & 0xffff == id).map(|x| x.0)).flatten(); if let Some(id) = id { end(h, id); } }
            }
            1
        }
        WM_NOTIFY => { let n = b as *const u32; if matches!(*n.add(4) as i32, -2 | -4) && TEXTS.contains(&(*(b as *const usize).add(1))) { let p = b as usize + 24 + 112; tell(h, 3, 0, p as isize); return 1 } 0 }
        WM_TIMER if a == 1 => { let n = ALL_TASKS.with(h, |t| t.marked.elapsed().as_millis() as usize).unwrap_or(0); if tell(h, 4, n, 0) != OK { ALL_TASKS.with(h, |t| t.marked = std::time::Instant::now()); } 1 }
        WM_COPY => { let t = ALL_TASKS.with(h, |t| t.a.texts.iter().filter(|t| !t.is_empty()).map(|t| link::plain(t)).collect::<Vec<_>>().join("\r\n\r\n")).unwrap_or_default(); crate::user::clip::put_text(h, &crate::win::w(&t)); 1 }
        WM_DESTROY => { tell(h, 5, 0, 0); 0 }
        WM_NCDESTROY => { if let Some(t) = ALL_TASKS.take(h) { for f in t.fonts { gdi::DeleteObject(f); } } 0 }
        // ---- what the program may change while it's open (TDM_…)
        0x465 => { let t = read(b as usize); ALL_TASKS.with(h, |x| { x.open = t.flags & OPEN != 0; x.ticked = t.flags & TICKED != 0; x.choice = first_choice(&t); x.a = t; }); fill(h); tell(h, 1, 0, 0); 1 }
        0x466 => { end(h, a as i32); 1 }
        0x467 => { let k = shown(h, PROGRESS); w(k, |w| if a != 0 { w.style |= 8 } else { w.style &= !8 }); msg::send(k, 0x40a, 0, 0); 1 }
        0x468 => { msg::send(shown(h, PROGRESS), 0x410, a, 0); 1 }
        0x469 => { msg::send(shown(h, PROGRESS), 0x406, b as usize & 0xffff, b >> 16 & 0xffff); 1 }
        0x46a => { msg::send(shown(h, PROGRESS), 0x402, a, 0); 1 }
        0x46b => { msg::send(shown(h, PROGRESS), 0x40a, a, b); 1 }
        // (0 the text, 1 what's behind the details, 2 the line at the bottom, 3 the headline)
        0x46c | 0x472 => { let k = [1, 2, 3, 0].get(a).copied().unwrap_or(1); let inst = ALL_TASKS.with(h, |t| t.a.inst).unwrap_or(0); let t = text(inst, b as usize); let had = ALL_TASKS.with(h, |x| !std::mem::replace(&mut x.a.texts[k], t.clone()).is_empty()) == Some(true); if had { paint::say(shown(h, TEXTS[k]), &words(&t)); settle(h); } else { fill(h); } 1 }
        0x46e => { let i = ALL_TASKS.with(h, |t| t.a.choices.iter().position(|c| c.0 == a as i32)).flatten(); if let Some(i) = i { click(shown(h, CHOICE + i)); } 1 }
        0x46f => { input::EnableWindow(shown(h, a & 0xffff), b as i32); 1 }
        0x470 => { let i = ALL_TASKS.with(h, |t| t.a.choices.iter().position(|c| c.0 == a as i32)).flatten(); if let Some(i) = i { input::EnableWindow(shown(h, CHOICE + i), b as i32); } 1 }
        0x471 => { CheckDlgButton(h, TICK as i32, a as u32); ALL_TASKS.with(h, |t| t.ticked = a != 0); if b != 0 { input::focus(shown(h, TICK)); } 1 }
        0x473 => 1,
        0x474 => { let (inst, own) = ALL_TASKS.with(h, |t| (t.a.inst, t.a.flags & if a == 0 { OWN_ICON } else { OWN_SMALL } != 0)).unwrap_or_default(); let i = icon(inst, b as usize, own); msg::send(shown(h, if a == 0 { ICON } else { SMALL }), 0x170, i, 0); 1 }
        _ => 0,
    }
}
fn first_choice(a: &Asked) -> i32 { if a.choices.iter().any(|c| c.0 == a.choice) { a.choice } else if a.flags & NO_CHOICE != 0 { 0 } else { a.choices.first().map_or(0, |c| c.0) } }

/// Gives the button, the choice, and whether the box was ticked.
unsafe fn run(a: Asked) -> (i32, i32, bool) {
    if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("it says: {}", a.texts.join(" | ").replace(['\r', '\n'], " ")); }
    let first = first_choice(&a);
    if !desk::there() { eprintln!("{}", a.texts.iter().filter(|t| !t.is_empty()).map(|t| link::plain(t)).collect::<Vec<_>>().join("\n")); return (a.buttons[0].0, first, false) }
    let parent = if a.owner != 0 && exists(a.owner) { crate::user::top_of(a.owner) } else { 0 };
    let on = parent != 0 && w(parent, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    if on { input::ReleaseCapture(); input::EnableWindow(parent, 0); }
    let title = if a.title.is_empty() { res::called() } else { a.title.clone() };
    let h = crate::user::create(Create { ex: 0, class: Named::Text("#32770".into()), text: crate::win::w(&title), style: WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, x: 0, y: 0, w: look::scaled(400), h: look::scaled(200), parent, menu: 0, inst: 0, with: 0 });
    if h == 0 { return (0, first, false) }
    let big = gdi::make_font(Asked2 { height: -look::scaled(18), weight: 600, charset: 1, name: "Segoe UI".into(), ..Asked2::default() });
    let usual = gdi::make_font(Asked2 { height: -look::scaled(14), weight: 400, charset: 1, name: "Segoe UI".into(), ..Asked2::default() });
    super::ALL.put(h, Dlg { wide: true, font: 0, own: false, end: None, default: 1, units: super::units(&look::ui_font()) });
    set_room(h, PROC, answer as *const () as usize);
    let flags = a.flags;
    ALL_TASKS.put(h, Task { open: flags & OPEN != 0, ticked: flags & TICKED != 0, choice: first, fonts: [big, usual], marked: std::time::Instant::now(), over: false, a });
    tell(h, 7, 0, 0);
    fill(h);
    let (o, r) = (if parent != 0 { crate::user::rect_of(parent) } else { look::work() }, crate::user::rect_of(h));
    crate::user::place(h, 0, o.l + (o.w() - r.w()) / 2, o.t + (o.h() - r.h()) / 2, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
    tell(h, 0, 0, 0);
    if flags & TIMER != 0 { msg::SetTimer(h, 1, 200, 0); }
    crate::user::show(h, 5);
    input::focus(w(h, |w| w.last_focus).unwrap_or(0));
    // (asked for before it goes)
    let got = std::cell::Cell::new((first, false));
    let parts = || if let Some(g) = ALL_TASKS.with(h, |t| (t.choice, t.ticked)) { got.set(g) };
    let going = msg::until(|m| { parts(); is_for(h, m) }, &|| !exists(h) || super::ALL.with(h, |d| d.end.is_some()) != Some(false));
    parts();
    let _ = going;
    let r = wait_for(h, parent, on) as i32;
    (r, got.get().0, got.get().1)
}
use crate::gdi::text::Asked as Asked2;

win! {
    fn TaskDialogIndirect(p: usize, button: *mut i32, choice: *mut i32, tick: *mut i32) -> Hr {
        if p == 0 || *(p as *const u32) < 90 { return ARGUMENT }
        let (b, c, t) = run(read(p));
        if !button.is_null() { *button = b; }
        if !choice.is_null() { *choice = c; }
        if !tick.is_null() { *tick = t as i32; }
        OK
    }
    fn TaskDialog(owner: usize, inst: usize, title: usize, head: usize, body: usize, std: u32, pic: usize, button: *mut i32) -> Hr {
        let mut buttons = common(std);
        if buttons.is_empty() { buttons.push((1, "OK".into())); }
        let a = Asked { owner, flags: 0, inst, title: text(inst, title), icon: pic, texts: [text(inst, head), text(inst, body), String::new(), String::new()], tick: String::new(), labels: Default::default(), small: 0, buttons, default: 0, choices: Vec::new(), choice: 0, call: 0, with: 0, wide: 0 };
        let r = run(a).0;
        if !button.is_null() { *button = r; }
        OK
    }
}
