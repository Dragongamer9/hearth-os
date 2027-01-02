//! The window of text a program runs in: a Linux terminal. What Windows does with functions is said to a terminal with its own signs, and the
//! keys it sends are made into Windows' key presses. How the terminal was is put back at the end.

use std::{collections::VecDeque, os::fd::{AsRawFd, FromRawFd, RawFd}, sync::{atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU32, Ordering::SeqCst}, Mutex, OnceLock}, time::{Duration, Instant}};

use crate::{facts, crt, file, k32::{self, get, Thing}, run, win::*};

// ---- the terminal
/// The one the program was started in, also when its words go somewhere else.
fn terminal() -> RawFd {
    static T: OnceLock<RawFd> = OnceLock::new();
    *T.get_or_init(|| unsafe { let f = libc::open(c"/dev/tty".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC | libc::O_NOCTTY); if f >= 0 { f } else { (0..3).find(|n| libc::isatty(*n) == 1).unwrap_or(-1) } })
}
fn say(t: &str) { let f = terminal(); if f >= 0 { crt::flush_all(); let b = t.as_bytes(); let mut at = 0; while at < b.len() { let n = unsafe { libc::write(f, b[at..].as_ptr() as _, b.len() - at) }; if n <= 0 { break } at += n as usize; } } }
/// Whether it's ours to ask something: a program in the background would be stopped for it.
fn ours() -> bool { let f = terminal(); f >= 0 && unsafe { libc::tcgetpgrp(f) == libc::getpgrp() } }

static WAS: OnceLock<[u8; size_of::<libc::termios>()]> = OnceLock::new();
static RAW: AtomicBool = AtomicBool::new(false);
static OTHER_SCREEN: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);
static COLORED: AtomicBool = AtomicBool::new(false);
/// What the program wants of its keys (ENABLE_…_INPUT) and of its words.
static IN: AtomicU32 = AtomicU32::new(0x1f7);
static OUT: AtomicU32 = AtomicU32::new(7);
static COLOR: AtomicU16 = AtomicU16::new(7);
static SIZE: AtomicU32 = AtomicU32::new(0);

fn first() -> Option<libc::termios> {
    let f = terminal();
    if f < 0 { return None }
    let b = WAS.get_or_init(|| unsafe { let mut t: libc::termios = std::mem::zeroed(); libc::tcgetattr(f, &mut t); std::mem::transmute(t) });
    Some(unsafe { std::mem::transmute::<[u8; size_of::<libc::termios>()], libc::termios>(*b) })
}
/// The keys as the program wants them: one by one (also while it reads them so), or by lines.
fn keys(one_by_one: bool) {
    if !ours() { return }
    let Some(mut t) = first() else { return };
    let m = IN.load(SeqCst);
    if one_by_one || m & 2 == 0 { t.c_lflag &= !(libc::ICANON | libc::ECHO); t.c_iflag &= !(libc::ICRNL | libc::IXON); t.c_cc[libc::VMIN] = 1; t.c_cc[libc::VTIME] = 0; } else if m & 4 == 0 { t.c_lflag &= !libc::ECHO; }
    if m & 1 == 0 { t.c_lflag &= !libc::ISIG; }
    RAW.store(one_by_one, SeqCst);
    unsafe { libc::tcsetattr(terminal(), libc::TCSADRAIN, &t); }
    watch();
}
/// Before it reads by lines: the way it has said it wants that.
pub fn by_lines() { if RAW.load(SeqCst) { keys(false); } }
/// Everything the way it was found. Safe to do from anywhere, also more than once.
pub fn put_back() {
    if terminal_known() {
        if OTHER_SCREEN.swap(false, SeqCst) { raw_say(b"\x1b[?1049l"); }
        if HIDDEN.swap(false, SeqCst) { raw_say(b"\x1b[?25h"); }
        if COLORED.swap(false, SeqCst) { raw_say(b"\x1b[0m"); }
        if let Some(b) = WAS.get() { if ours() { unsafe { libc::tcsetattr(terminal(), libc::TCSADRAIN, b.as_ptr() as _); } } }
    }
}
fn terminal_known() -> bool { WAS.get().is_some() || OTHER_SCREEN.load(SeqCst) || HIDDEN.load(SeqCst) || COLORED.load(SeqCst) }
fn raw_say(b: &[u8]) { unsafe { libc::write(terminal(), b.as_ptr() as _, b.len()); } }

// ---- Ctrl+C and the like
static WHO: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static BELL: AtomicI32 = AtomicI32::new(-1);
static NOT_C: AtomicBool = AtomicBool::new(false);
extern "C" fn came(s: i32) { let b = [s as u8]; unsafe { libc::write(BELL.load(SeqCst), b.as_ptr() as _, 1); } }
unsafe extern "win64" fn listener(fd: usize) -> u32 {
    let mut b = [0u8];
    while libc::read(fd as i32, b.as_mut_ptr() as _, 1) == 1 {
        // CTRL_C_EVENT, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT
        let what = match b[0] as i32 { libc::SIGINT => 0, libc::SIGQUIT => 1, _ => 2 };
        if what == 0 && NOT_C.load(SeqCst) { continue }
        let all = WHO.lock().unwrap().clone();
        if all.iter().rev().any(|f| { let f: extern "win64" fn(u32) -> i32 = std::mem::transmute(*f); f(what) != 0 }) && what != 2 { continue }
        run::end(0xc000_013a);
    }
    0
}
/// From now on it's told to the program, and nothing ends before the terminal is put back.
fn watch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let mut p = [0; 2];
        if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) != 0 { return }
        BELL.store(p[1], SeqCst);
        if run::thread(listener as *const () as usize, p[0] as usize, 0, |_| {}, |_| {}).is_err() { return }
        for s in [libc::SIGINT, libc::SIGQUIT, libc::SIGHUP, libc::SIGTERM] { let mut a: libc::sigaction = std::mem::zeroed(); a.sa_sigaction = came as *const () as usize; a.sa_flags = libc::SA_RESTART; libc::sigaction(s, &a, std::ptr::null_mut()); }
    });
}

// ---- keys
/// One press, as KEY_EVENT_RECORD has it: which key, where it is on a keyboard, its letter, what's held with it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Press { key: u16, scan: u16, letter: u16, held: u32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Key(bool, Press), Size(u16, u16), Mouse(u16, u16, u32, u32, u32), Focus(bool) }
static CAME: Mutex<VecDeque<What>> = Mutex::new(VecDeque::new());
static HALF: Mutex<Vec<u8>> = Mutex::new(Vec::new());
const SHIFT: u32 = 0x10;
const CTRL: u32 = 8;
const ALT: u32 = 2;
const FAR: u32 = 0x100;

fn scan(key: u16) -> u16 {
    match key { 0x08 => 14, 0x09 => 15, 0x0d => 28, 0x1b => 1, 0x20 => 57, 0x21 => 73, 0x22 => 81, 0x23 => 79, 0x24 => 71, 0x25 => 75, 0x26 => 72, 0x27 => 77, 0x28 => 80, 0x2d => 82, 0x2e => 83, 0x30 => 11, 0x31..=0x39 => key - 0x2f, 0x70..=0x79 => key - 0x70 + 59, 0x7a => 87, 0x7b => 88, 0xba => 39, 0xbb => 13, 0xbc => 51, 0xbd => 12, 0xbe => 52, 0xbf => 53, 0xc0 => 41, 0xdb => 26, 0xdc => 43, 0xdd => 27, 0xde => 40, 0x41..=0x5a => b"\x1e\x30\x2e\x20\x12\x21\x22\x23\x17\x24\x25\x26\x32\x31\x18\x19\x10\x13\x1f\x14\x16\x2f\x11\x2d\x15\x2c"[key as usize - 0x41] as u16, _ => 0 }
}
/// The key a letter is on, on an American keyboard.
fn key_of(c: char) -> (u16, u32) {
    match c {
        'a'..='z' => (c as u16 - 32, 0), 'A'..='Z' => (c as u16, SHIFT), '0'..='9' => (c as u16, 0), ' ' => (0x20, 0), '\r' => (0x0d, 0), '\n' => (0x0d, CTRL), '\t' => (9, 0), '\x1b' => (0x1b, 0), '\x08' => (8, CTRL), '\x7f' => (8, 0),
        '\0' => (0x32, CTRL | SHIFT), '\x01'..='\x1a' => (c as u16 + 64, CTRL), '\x1c'..='\x1f' => ([0xdc, 0xdd, 0x36, 0xbd][c as usize - 0x1c], CTRL),
        _ => { for (i, s) in [")0", "!1", "@2", "#3", "$4", "%5", "^6", "&7", "*8", "(9"].into_iter().enumerate() { if s.starts_with(c) { return (0x30 + i as u16, SHIFT) } } for (k, s) in [(0xba, ";:"), (0xbb, "=+"), (0xbc, ",<"), (0xbd, "-_"), (0xbe, ".>"), (0xbf, "/?"), (0xc0, "`~"), (0xdb, "[{"), (0xdc, "\\|"), (0xdd, "]}"), (0xde, "'\"")] { if let Some(i) = s.find(c) { return (k, if i > 0 { SHIFT } else { 0 }) } } (0, 0) }
    }
}
fn press(out: &mut Vec<What>, key: u16, letter: u16, held: u32) { let p = Press { key, scan: scan(key), letter, held }; out.push(What::Key(true, p)); out.push(What::Key(false, p)); }
fn letter(out: &mut Vec<What>, c: char, alt: u32) { let (k, h) = key_of(c); let c = if c == '\x7f' { '\x08' } else if c == '\x08' { '\x7f' } else { c }; let mut b = [0; 2]; for u in c.encode_utf16(&mut b) { press(out, k, *u, h | alt); } }

/// What a terminal sent, as key presses. Gives how much of it was used: the rest is the beginning of something. `all`: nothing more comes.
fn understood(b: &[u8], all: bool, out: &mut Vec<What>) -> usize {
    let mut at = 0;
    while at < b.len() {
        let r = &b[at..];
        if r[0] != 0x1b {
            let n = match r[0] { 0xf0.. => 4, 0xe0.. => 3, 0xc0.. => 2, _ => 1 };
            if r.len() < n && !all { return at }
            let n = n.min(r.len());
            letter(out, std::str::from_utf8(&r[..n]).ok().and_then(|t| t.chars().next()).unwrap_or('\u{fffd}'), 0);
            at += n;
            continue;
        }
        if r.len() == 1 { if !all { return at } letter(out, '\x1b', 0); at += 1; continue }
        if r[1] != b'[' && r[1] != b'O' { if r[1] == 0x1b { letter(out, '\x1b', 0); at += 1; continue } let n = match r[1] { 0xf0.. => 4, 0xe0.. => 3, 0xc0.. => 2, _ => 1 }; if r.len() < n + 1 && !all { return at } let n = n.min(r.len() - 1); letter(out, std::str::from_utf8(&r[1..1 + n]).ok().and_then(|t| t.chars().next()).unwrap_or('\u{fffd}'), ALT); at += 1 + n; continue }
        let Some(e) = r[2..].iter().position(|c| (0x40..0x7f).contains(c)).map(|i| i + 2) else { if !all { return at } letter(out, '\x1b', 0); at += 1; continue };
        let said = std::str::from_utf8(&r[2..e]).unwrap_or("");
        at += e + 1;
        if let Some(m) = said.strip_prefix('<') {
            // a mouse: which button, where; M goes down, m goes up
            let n: Vec<u32> = m.split(';').filter_map(|n| n.parse().ok()).collect();
            if let [k, x, y] = n[..] { let held = if k & 4 != 0 { SHIFT } else { 0 } | if k & 8 != 0 { ALT } else { 0 } | if k & 16 != 0 { CTRL } else { 0 }; let (buttons, flags) = if k & 64 != 0 { (if k & 1 == 0 { 120u32 << 16 } else { (-120i32 as u32) << 16 }, 4) } else { (if r[e] == b'm' || k & 3 == 3 { 0 } else { [1, 4, 2][k as usize & 3] }, if k & 32 != 0 { 1 } else { 0 }) }; out.push(What::Mouse(x.saturating_sub(1) as u16, y.saturating_sub(1) as u16, buttons, held, flags)); }
            continue;
        }
        let n: Vec<u32> = said.split(';').map(|n| n.parse().unwrap_or(1)).collect();
        let m = n.get(1).copied().unwrap_or(1).saturating_sub(1);
        let held = if m & 1 != 0 { SHIFT } else { 0 } | if m & 2 != 0 { ALT } else { 0 } | if m & 4 != 0 { CTRL } else { 0 };
        let key = match r[e] {
            b'A' => 0x26, b'B' => 0x28, b'C' => 0x27, b'D' => 0x25, b'H' => 0x24, b'F' => 0x23, b'P' => 0x70, b'Q' => 0x71, b'R' if n.len() < 2 || r[1] == b'O' => 0x72, b'S' => 0x73,
            b'Z' => { press(out, 9, 9, SHIFT); continue }
            b'I' => { out.push(What::Focus(true)); continue }
            b'O' => { out.push(What::Focus(false)); continue }
            b'~' => match n[0] { 1 | 7 => 0x24, 2 => 0x2d, 3 => 0x2e, 4 | 8 => 0x23, 5 => 0x21, 6 => 0x22, k @ 11..=15 => 0x70 + k as u16 - 11, k @ 17..=21 => 0x75 + k as u16 - 17, 23 => 0x7a, 24 => 0x7b, _ => continue },
            _ => continue,
        };
        press(out, key, 0, held | if (0x21..0x2f).contains(&key) { FAR } else { 0 });
    }
    at
}
fn size() -> Option<(u16, u16)> { let mut s: libc::winsize = unsafe { std::mem::zeroed() }; let f = terminal(); (f >= 0 && unsafe { libc::ioctl(f, libc::TIOCGWINSZ, &mut s) } == 0 && s.ws_col > 0).then_some((s.ws_col, s.ws_row)) }

/// Takes what has come until now, and waits for something at most this long.
fn gather(ms: i32) {
    let f = terminal();
    if f < 0 { return }
    if !RAW.load(SeqCst) { keys(true); }
    if let Some((x, y)) = size() { let n = (x as u32) << 16 | y as u32; let was = SIZE.swap(n, SeqCst); if was != 0 && was != n && IN.load(SeqCst) & 8 != 0 { CAME.lock().unwrap().push_back(What::Size(x, y)); } }
    let mut ms = ms;
    loop {
        let mut p = libc::pollfd { fd: f, events: libc::POLLIN, revents: 0 };
        let mut h = HALF.lock().unwrap();
        // (an Esc alone and the beginning of an arrow key look the same: what belongs together comes at once)
        let n = unsafe { libc::poll(&mut p, 1, if h.is_empty() { ms } else { 25 }) };
        let all = n <= 0;
        if n > 0 { let mut b = [0u8; 1024]; let k = unsafe { libc::read(f, b.as_mut_ptr() as _, b.len()) }; if k <= 0 { return } h.extend(&b[..k as usize]); }
        let mut out = Vec::new();
        if IN.load(SeqCst) & 0x200 != 0 { for c in String::from_utf8_lossy(&h).encode_utf16() { press(&mut out, 0, c, 0); } h.clear(); } else { let used = understood(&h, all, &mut out); h.drain(..used); }
        drop(h);
        CAME.lock().unwrap().extend(out);
        if all { return }
        ms = 0;
    }
}
/// Whether there's a key to read: what waiting for the console's input means.
pub fn waiting() -> bool { if !CAME.lock().unwrap().is_empty() { return true } gather(0); !CAME.lock().unwrap().is_empty() }
fn next(wait: bool) -> Option<What> { loop { if let Some(x) = CAME.lock().unwrap().pop_front() { return Some(x) } if terminal() < 0 { return None } gather(if wait { 200 } else { 0 }); if !wait { return CAME.lock().unwrap().pop_front() } } }

/// Where the cursor is: the terminal is asked, and one that doesn't answer isn't asked again.
fn cursor() -> (u16, u16) {
    static MUTE: AtomicBool = AtomicBool::new(false);
    if MUTE.load(SeqCst) || !ours() { return (0, 0) }
    let was = RAW.load(SeqCst);
    if !was { keys(true); }
    say("\x1b[6n");
    let (f, end, mut got, mut at) = (terminal(), Instant::now() + Duration::from_millis(300), Vec::new(), None);
    while at.is_none() && Instant::now() < end {
        let mut p = libc::pollfd { fd: f, events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut p, 1, 20) } <= 0 { continue }
        let mut b = [0u8; 256];
        let n = unsafe { libc::read(f, b.as_mut_ptr() as _, b.len()) };
        if n <= 0 { break }
        got.extend(&b[..n as usize]);
        // (what else was typed in the meantime stays)
        for e in (0..got.len()).filter(|i| got[*i] == b'R') { if let Some(a) = got[..e].iter().rposition(|c| *c == 0x1b) { let t = String::from_utf8_lossy(&got[a + 1..e]).into_owned(); if let Some((y, x)) = t.strip_prefix('[').and_then(|t| t.split_once(';')).and_then(|(y, x)| Some((y.parse::<u16>().ok()?, x.parse::<u16>().ok()?))) { at = Some((x.max(1) - 1, y.max(1) - 1)); got.drain(a..=e); break } } }
    }
    if !got.is_empty() { HALF.lock().unwrap().extend(got); }
    if at.is_none() { MUTE.store(true, SeqCst); }
    if !was { keys(false); }
    at.unwrap_or((0, 0))
}

// ---- colors: the same eight, in the order Linux counts them
fn paint(a: u16) -> String { let c = |n: u16| (n & 1) << 2 | n & 2 | (n & 4) >> 2; if a & 0xff == 7 { "\x1b[0m".into() } else { format!("\x1b[0;{};{}m", c(a) + if a & 8 != 0 { 90 } else { 30 }, if a & 0xf0 == 0 { 49 } else { c(a >> 4) + if a & 0x80 != 0 { 100 } else { 40 } }) } }
/// Somewhere else on the screen, and back.
fn elsewhere(x: i16, y: i16, what: &str) { say(&format!("\x1b7\x1b[{};{}H{what}\x1b8", y + 1, x + 1)); }
fn is_screen(h: Handle) -> bool { if get(h).is_some_and(|t| matches!(&*t, Thing::File(f) if f.screen())) { true } else { set_error(err::HANDLE); false } }
static FILLED: Mutex<Option<(i16, i16, u32, String)>> = Mutex::new(None);
fn fill(h: Handle, t: String, n: u32, at: u32, done: *mut u32) -> i32 {
    if !is_screen(h) { return 0 }
    let (x, y) = (at as i16, (at >> 16) as i16);
    let (w, rows) = size().unwrap_or((80, 25));
    // (never past the last place: there the terminal would move everything up)
    let n = n.min((w as u32 * rows as u32).saturating_sub(y.max(0) as u32 * w as u32 + x.max(0) as u32));
    let text = t.repeat(n as usize);
    elsewhere(x, y, &text);
    *FILLED.lock().unwrap() = Some((x, y, n, text));
    if !done.is_null() { unsafe { *done = n; } }
    1
}
static TITLE: Mutex<String> = Mutex::new(String::new());
fn title(t: String) -> i32 { let clean: String = t.chars().filter(|c| !c.is_control()).collect(); if unsafe { libc::isatty(1) } == 1 { say(&format!("\x1b]0;{clean}\x07")); } *TITLE.lock().unwrap() = t; 1 }

/// An INPUT_RECORD: what it is (0), and at 4 what it says.
unsafe fn record(to: *mut u8, x: What, narrow_ones: bool) {
    std::ptr::write_bytes(to, 0, 20);
    let (two, four) = (|o: usize, v: u16| *(to.add(o) as *mut u16) = v, |o: usize, v: u32| *(to.add(o) as *mut u32) = v);
    match x {
        What::Key(down, p) => { two(0, 1); four(4, down as u32); two(8, 1); two(10, p.key); two(12, p.scan); two(14, if narrow_ones && p.letter > 127 { b'?' as u16 } else { p.letter }); four(16, p.held); }
        What::Mouse(x, y, b, held, f) => { two(0, 2); two(4, x); two(6, y); four(8, b); four(12, held); four(16, f); }
        What::Size(x, y) => { two(0, 4); two(4, x); two(6, y); }
        What::Focus(on) => { two(0, 0x10); four(4, on as u32); }
    }
}
unsafe fn events(h: Handle, to: *mut u8, room: u32, n: *mut u32, narrow_ones: bool, take: bool) -> i32 {
    if !is_screen(h) { return 0 }
    *n = 0;
    if take { let Some(x) = next(true) else { set_error(err::HANDLE); return 0 }; CAME.lock().unwrap().push_front(x); } else { gather(0); }
    let mut c = CAME.lock().unwrap();
    for i in 0..room as usize { let Some(x) = (if take { c.pop_front() } else { c.get(i).copied() }) else { break }; record(to.add(i * 20), x, narrow_ones); *n += 1; }
    1
}

// ---- single keys, as the C library gives them: a key without a letter is two (0 or 0xe0, then where it is)
static AGAIN: Mutex<Vec<i32>> = Mutex::new(Vec::new());
fn key(wait: bool) -> Option<i32> {
    if let Some(c) = AGAIN.lock().unwrap().pop() { return Some(c) }
    crt::flush_all();
    loop {
        let What::Key(true, p) = next(wait)? else { continue };
        if p.letter != 0 || p.key == 0x32 { if p.held & ALT != 0 { AGAIN.lock().unwrap().push(p.scan as i32); return Some(0) } return Some(p.letter as i32) }
        if p.key == 0 { continue }
        let s = if p.held & CTRL != 0 { match p.key { 0x25 => 115, 0x27 => 116, 0x24 => 119, 0x23 => 117, 0x21 => 134, 0x22 => 118, 0x26 => 141, 0x28 => 145, 0x70..=0x79 => p.key - 0x70 + 94, _ => p.scan } } else if p.held & SHIFT != 0 && (0x70..=0x79).contains(&p.key) { p.key - 0x70 + 84 } else { match p.key { 0x7a => 133, 0x7b => 134, _ => p.scan } };
        AGAIN.lock().unwrap().push(s as i32);
        return Some(if (0x21..0x2f).contains(&p.key) || p.key >= 0x7a { 0xe0 } else { 0 });
    }
}
/// (letters that take more than one byte in UTF-8 come one byte after the other)
fn key_byte() -> i32 { let Some(c) = key(true) else { return -1 }; if c < 128 || c == 0xe0 && !AGAIN.lock().unwrap().is_empty() { return c } let b = String::from_utf16_lossy(&[c as u16]).into_bytes(); AGAIN.lock().unwrap().extend(b[1..].iter().rev().map(|b| *b as i32)); b[0] as i32 }

/// A line typed at the terminal, or what there is of it.
unsafe fn line(h: Handle, n: usize) -> Result<Vec<u8>, u32> {
    let mut b = vec![0u8; n.max(1)];
    if IN.load(SeqCst) & 2 == 0 && is_screen(h) {
        // (without lines: each key's letter as it comes)
        crt::flush_all();
        let mut v = Vec::new();
        while v.is_empty() || (v.len() < n && waiting()) { match next(true) { Some(What::Key(true, p)) if p.letter != 0 => v.extend(String::from_utf16_lossy(&[p.letter]).into_bytes()), Some(_) => {} None => break } }
        return Ok(v)
    }
    let k = file::read(h, b.as_mut_ptr(), b.len(), std::ptr::null_mut())?;
    b.truncate(k);
    Ok(b)
}
static REST: Mutex<Vec<u8>> = Mutex::new(Vec::new());
unsafe fn read_line(h: Handle, room: usize) -> Result<Vec<u8>, u32> {
    let mut r = REST.lock().unwrap();
    if r.is_empty() { let mut b = line(h, 8192)?; if b.ends_with(b"\n") { b.pop(); b.extend(b"\r\n"); } *r = b; }
    let t = String::from_utf8_lossy(&r).into_owned();
    let mut take = 0;
    for c in t.chars() { if take + c.len_utf8() > room { break } take += c.len_utf8(); }
    let take = take.min(r.len()).max(usize::from(!t.is_empty()));
    Ok(r.drain(..take).collect())
}
struct Cells { x: i16, y: i16, text: String }
/// Letters with their colors (CHAR_INFO) from a part of a picture, a row at a time.
unsafe fn cells(from: *const [u16; 2], size: u32, at: u32, to: *mut i16, narrow_ones: bool) -> Vec<Cells> {
    let (w, fx, fy) = (size as i16 as isize, at as i16 as isize, (at >> 16) as i16 as isize);
    let (l, t, r, b) = (*to, *to.add(1), *to.add(2), *to.add(3));
    (t..=b).map(|y| {
        let (mut text, mut now) = (String::new(), u16::MAX);
        for x in l..=r { let c = *from.offset((fy + (y - t) as isize) * w + fx + (x - l) as isize); if c[1] != now { text += &paint(c[1]); now = c[1]; } text.push(char::from_u32(if narrow_ones { c[0] as u32 & 0xff } else { c[0] as u32 }).filter(|c| !c.is_control()).unwrap_or(' ')); }
        Cells { x: l, y, text }
    }).collect()
}
unsafe fn show(h: Handle, c: Vec<Cells>) -> i32 { if !is_screen(h) { return 0 } let now = paint(COLOR.load(SeqCst)); for c in c { elsewhere(c.x, c.y, &c.text); } say(&now); COLORED.store(true, SeqCst); 1 }

win! {
    fn GetConsoleMode(h: Handle, m: *mut u32) -> i32 { let t = get(h); let Some(Thing::File(f)) = t.as_deref() else { set_error(err::HANDLE); return 0 }; if !f.screen() { set_error(err::HANDLE); return 0 } *m = if is_input(h) { IN.load(SeqCst) } else { OUT.load(SeqCst) }; 1 }
    fn SetConsoleMode(h: Handle, m: u32) -> i32 { if !is_screen(h) { return 0 } if is_input(h) { let was = IN.swap(m, SeqCst); if (was ^ m) & 7 != 0 { keys(false); } if (was ^ m) & 0x10 != 0 && m & 0x200 == 0 { say(if m & 0x10 != 0 && m & 0x40 == 0 { "\x1b[?1002h\x1b[?1006h" } else { "\x1b[?1002l\x1b[?1006l" }); } } else { OUT.store(m, SeqCst); } 1 }
    fn GetConsoleCP() -> u32 { 65001 }
    fn GetConsoleOutputCP() -> u32 { 65001 }
    fn SetConsoleCP(p: u32) -> i32 { 1 }
    fn SetConsoleOutputCP(p: u32) -> i32 { 1 }
    fn SetConsoleCtrlHandler(f: Back, on: i32) -> i32 {
        if f == 0 { NOT_C.store(on != 0, SeqCst); if on != 0 { watch(); } return 1 }
        let mut w = WHO.lock().unwrap();
        if on != 0 { w.push(f); drop(w); watch(); return 1 }
        match w.iter().rposition(|x| *x == f) { Some(i) => { w.remove(i); 1 } None => { set_error(err::PARAMETER); 0 } }
    }
    fn GenerateConsoleCtrlEvent(what: u32, group: u32) -> i32 { crt::flush_all(); (libc::kill(if group == 0 { 0 } else { group as i32 }, if what == 0 { libc::SIGINT } else { libc::SIGQUIT }) == 0) as i32 }
    fn SetConsoleTitleW(t: *const u16) -> i32 { title(wide(t)) }
    fn SetConsoleTitleA(t: *const u8) -> i32 { title(narrow(t)) }
    fn GetConsoleTitleW(to: *mut u16, n: u32) -> u32 { let v = w(&TITLE.lock().unwrap()); put(&v[..v.len().min(n.saturating_sub(1) as usize)], to, n as usize); v.len() as u32 }
    fn GetConsoleTitleA(to: *mut u8, n: u32) -> u32 { let v = TITLE.lock().unwrap().clone().into_bytes(); put(&v[..v.len().min(n.saturating_sub(1) as usize)], to, n as usize); v.len() as u32 }
    fn GetConsoleWindow() -> Handle { 0 }
    fn AllocConsole() -> i32 { if terminal() >= 0 { set_error(err::DENIED); 0 } else { set_error(facts::ERROR_NOT_SUPPORTED); 0 } }
    fn FreeConsole() -> i32 { 1 }
    fn AttachConsole(p: u32) -> i32 { set_error(if terminal() >= 0 { err::DENIED } else { err::HANDLE }); 0 }
    fn GetConsoleProcessList(to: *mut u32, n: u32) -> u32 { if n < 2 { return 2 } *to = std::process::id(); *to.add(1) = libc::getppid() as u32; 2 }
    fn SetConsoleTextAttribute(h: Handle, a: u16) -> i32 { if !is_screen(h) { return 0 } COLOR.store(a, SeqCst); COLORED.store(a & 0xff != 7, SeqCst); say(&paint(a)); 1 }
    fn GetConsoleScreenBufferInfo(h: Handle, p: *mut i16) -> i32 {
        if !is_screen(h) { return 0 }
        let Some((x, y)) = size() else { set_error(err::HANDLE); return 0 };
        crt::flush_all();
        let (cx, cy) = cursor();
        let (x, y) = (x as i16, y as i16);
        for (i, v) in [x, y, cx as i16, cy as i16, COLOR.load(SeqCst) as i16, 0, 0, x - 1, y - 1, x, y].into_iter().enumerate() { *p.add(i) = v; }
        1
    }
    fn GetLargestConsoleWindowSize(h: Handle) -> u32 { size().map_or(0, |(x, y)| x as u32 | (y as u32) << 16) }
    fn SetConsoleCursorPosition(h: Handle, at: u32) -> i32 { if !is_screen(h) { return 0 } say(&format!("\x1b[{};{}H", (at >> 16) as i16 + 1, at as i16 + 1)); 1 }
    fn GetConsoleCursorInfo(h: Handle, p: *mut u32) -> i32 { if !is_screen(h) { return 0 } *p = 25; *p.add(1) = !HIDDEN.load(SeqCst) as u32; 1 }
    fn SetConsoleCursorInfo(h: Handle, p: *const u32) -> i32 { if !is_screen(h) { return 0 } let see = *p.add(1) != 0; HIDDEN.store(!see, SeqCst); say(if see { "\x1b[?25h" } else { "\x1b[?25l" }); 1 }
    // (how big it is is up to who has the window: a program can only ask for what it already is)
    fn SetConsoleScreenBufferSize(h: Handle, to: u32) -> i32 { if !is_screen(h) { return 0 } if GetLargestConsoleWindowSize(h) == to { 1 } else { set_error(err::PARAMETER); 0 } }
    fn SetConsoleWindowInfo(h: Handle, whole: i32, r: *const i16) -> i32 { if !is_screen(h) { return 0 } let (x, y) = size().unwrap_or((80, 25)); if (*r.add(2) - *r + 1) as u16 <= x && (*r.add(3) - *r.add(1) + 1) as u16 <= y { 1 } else { set_error(err::PARAMETER); 0 } }
    // A second screen is the terminal's other one. (What's written to it before it's the one that's seen shows at once.)
    fn CreateConsoleScreenBuffer(access: u32, share: u32, sec: usize, f: u32, d: usize) -> Handle { let t = terminal(); if t < 0 { set_error(err::HANDLE); return BAD } let h = k32::add(Thing::File(file::Open::of(std::fs::File::from_raw_fd(libc::fcntl(t, libc::F_DUPFD_CLOEXEC, 10)), Default::default()))); SECOND.lock().unwrap().push(h); h }
    fn SetConsoleActiveScreenBuffer(h: Handle) -> i32 { if !is_screen(h) { return 0 } let second = SECOND.lock().unwrap().contains(&h); if OTHER_SCREEN.swap(second, SeqCst) != second { say(if second { "\x1b[?1049h" } else { "\x1b[?1049l" }); } 1 }
    fn FillConsoleOutputCharacterA(h: Handle, c: u8, n: u32, at: u32, done: *mut u32) -> i32 { fill(h, (if (32..127).contains(&c) { c as char } else { ' ' }).to_string(), n, at, done) }
    fn FillConsoleOutputCharacterW(h: Handle, c: u16, n: u32, at: u32, done: *mut u32) -> i32 { fill(h, char::from_u32(c as u32).filter(|c| !c.is_control()).unwrap_or(' ').to_string(), n, at, done) }
    // (a terminal can't say what's written somewhere, so only what was just filled can get another color)
    fn FillConsoleOutputAttribute(h: Handle, a: u16, n: u32, at: u32, done: *mut u32) -> i32 {
        if !is_screen(h) { return 0 }
        let f = FILLED.lock().unwrap().clone();
        match f { Some((x, y, k, t)) if (x, y) == (at as i16, (at >> 16) as i16) && n >= k => { if a != COLOR.load(SeqCst) { elsewhere(x, y, &format!("{}{t}{}", paint(a), paint(COLOR.load(SeqCst)))); } } _ if a == COLOR.load(SeqCst) => {} _ => { set_error(facts::ERROR_NOT_SUPPORTED); return 0 } }
        if !done.is_null() { *done = n; }
        1
    }
    fn WriteConsoleOutputCharacterA(h: Handle, t: *const u8, n: u32, at: u32, done: *mut u32) -> i32 { if !is_screen(h) { return 0 } elsewhere(at as i16, (at >> 16) as i16, &String::from_utf8_lossy(std::slice::from_raw_parts(t, n as usize)).replace(char::is_control, " ")); *done = n; 1 }
    fn WriteConsoleOutputCharacterW(h: Handle, t: *const u16, n: u32, at: u32, done: *mut u32) -> i32 { if !is_screen(h) { return 0 } elsewhere(at as i16, (at >> 16) as i16, &String::from_utf16_lossy(std::slice::from_raw_parts(t, n as usize)).replace(char::is_control, " ")); *done = n; 1 }
    fn WriteConsoleOutputA(h: Handle, from: *const [u16; 2], size: u32, at: u32, to: *mut i16) -> i32 { show(h, cells(from, size, at, to, true)) }
    fn WriteConsoleOutputW(h: Handle, from: *const [u16; 2], size: u32, at: u32, to: *mut i16) -> i32 { show(h, cells(from, size, at, to, false)) }

    fn WriteConsoleW(h: Handle, t: *const u16, n: u32, done: *mut u32, x: usize) -> i32 {
        if !is_screen(h) { return 0 }
        // (a letter that takes two of them can come in two halves)
        static HALF: AtomicU16 = AtomicU16::new(0);
        let mut v = std::slice::from_raw_parts(t, n as usize).to_vec();
        let h0 = HALF.swap(0, SeqCst);
        if h0 != 0 { v.insert(0, h0); }
        if v.last().is_some_and(|c| (0xd800..0xdc00).contains(c)) { HALF.store(v.pop().unwrap_or(0), SeqCst); }
        let s = String::from_utf16_lossy(&v);
        match file::write(h, s.as_ptr(), s.len(), std::ptr::null_mut()) { Ok(_) => { if !done.is_null() { *done = n; } 1 } Err(e) => { set_error(e); 0 } }
    }
    fn WriteConsoleA(h: Handle, t: *const u8, n: u32, done: *mut u32, x: usize) -> i32 { if !is_screen(h) { return 0 } file::WriteFile(h, t, n, done, std::ptr::null_mut()) }
    fn ReadConsoleW(h: Handle, to: *mut u16, n: u32, done: *mut u32, x: usize) -> i32 { if !is_screen(h) { return 0 } match read_line(h, n as usize) { Ok(b) => { let v = w(&String::from_utf8_lossy(&b)); let k = v.len().min(n as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), to, k); *done = k as u32; 1 } Err(e) => { set_error(e); 0 } } }
    fn ReadConsoleA(h: Handle, to: *mut u8, n: u32, done: *mut u32, x: usize) -> i32 { if !is_screen(h) { return 0 } match read_line(h, n as usize) { Ok(b) => { std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len()); *done = b.len() as u32; 1 } Err(e) => { set_error(e); 0 } } }
    fn ReadConsoleInputW(h: Handle, to: *mut u8, n: u32, done: *mut u32) -> i32 { events(h, to, n, done, false, true) }
    fn ReadConsoleInputA(h: Handle, to: *mut u8, n: u32, done: *mut u32) -> i32 { events(h, to, n, done, true, true) }
    fn PeekConsoleInputW(h: Handle, to: *mut u8, n: u32, done: *mut u32) -> i32 { events(h, to, n, done, false, false) }
    fn PeekConsoleInputA(h: Handle, to: *mut u8, n: u32, done: *mut u32) -> i32 { events(h, to, n, done, true, false) }
    fn GetNumberOfConsoleInputEvents(h: Handle, n: *mut u32) -> i32 { if !is_screen(h) { return 0 } gather(0); *n = CAME.lock().unwrap().len() as u32; 1 }
    fn FlushConsoleInputBuffer(h: Handle) -> i32 { if !is_screen(h) { return 0 } gather(0); CAME.lock().unwrap().clear(); 1 }

    fn _getch() -> i32 { key_byte() }
    fn _getch_nolock() -> i32 { key_byte() }
    fn _getche() -> i32 { let c = key_byte(); if c > 0 { _putch(c); } c }
    fn _getwch() -> u16 { key(true).map_or(0xffff, |c| c as u16) }
    fn _getwche() -> u16 { let c = _getwch(); _putwch(c); c }
    fn _ungetch(c: i32) -> i32 { AGAIN.lock().unwrap().push(c); c }
    fn _kbhit() -> i32 { if !AGAIN.lock().unwrap().is_empty() { return 1 } gather(0); CAME.lock().unwrap().iter().any(|x| matches!(x, What::Key(true, p) if p.letter != 0 || p.key != 0)) as i32 }
    fn _putch(c: i32) -> i32 { crt::flush_all(); raw_say(&[c as u8]); c }
    fn _putwch(c: u16) -> u16 { say(&String::from_utf16_lossy(&[c])); c }
    fn _cputs(t: *const u8) -> i32 { say(&narrow(t)); 0 }
    fn _cputws(t: *const u16) -> i32 { say(&wide(t)); 0 }
    fn __conio_common_vcprintf(o: u64, f: crt::Text, l: usize, a: crt::Args) -> i32 { let b = crate::fmt::format(&crt::a8(f), a, false); say(&String::from_utf8_lossy(&b)); b.len() as i32 }
}
static SECOND: Mutex<Vec<Handle>> = Mutex::new(Vec::new());
/// The console's own input: what the program was started with, or what it opened as CONIN$ to read.
fn is_input(h: Handle) -> bool { if h == file::three()[0] || h == 4 { return true } if h == 8 || h == 12 || file::three().contains(&h) { return false } get(h).is_some_and(|t| match &*t { Thing::File(f) => unsafe { let m = libc::fcntl(f.file.as_raw_fd(), libc::F_GETFL); m & libc::O_ACCMODE == libc::O_RDONLY || (m & libc::O_ACCMODE == libc::O_RDWR && !SECOND.lock().unwrap().contains(&h) && f.is_conin()) }, _ => false }) }

#[cfg(test)]
mod tests {
    use super::*;

    fn all(b: &[u8]) -> Vec<(u16, u16, u32)> { let mut o = Vec::new(); assert_eq!(understood(b, true, &mut o), b.len()); o.iter().filter_map(|x| match x { What::Key(true, p) => Some((p.key, p.letter, p.held)), _ => None }).collect() }

    #[test]
    fn what_a_terminal_sends_is_which_key() {
        assert_eq!(all(b"aA1!"), [(0x41, 97, 0), (0x41, 65, SHIFT), (0x31, 49, 0), (0x31, 33, SHIFT)]);
        assert_eq!(all(b"\r\x7f\x03\x1b"), [(13, 13, 0), (8, 8, 0), (0x43, 3, CTRL), (0x1b, 0x1b, 0)]);
        assert_eq!(all(b"\x1b[A\x1bOD\x1b[1;5C\x1b[3~\x1b[15~"), [(0x26, 0, FAR), (0x25, 0, FAR), (0x27, 0, CTRL | FAR), (0x2e, 0, FAR), (0x74, 0, 0)]);
        assert_eq!(all("é\x1bx".as_bytes()), [(0, 0xe9, 0), (0x58, 120, ALT)]);
        // the beginning of something waits for the rest
        for b in [&b"\x1b"[..], b"\x1b[", b"\x1b[1;5", "é".as_bytes().split_at(1).0] { assert_eq!(understood(b, false, &mut Vec::new()), 0); }
    }

    #[test]
    fn colors() { assert_eq!(paint(7), "\x1b[0m"); assert_eq!(paint(0x0c), "\x1b[0;91;49m"); assert_eq!(paint(0x1f), "\x1b[0;97;44m"); }
}
