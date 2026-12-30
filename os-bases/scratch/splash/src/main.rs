//! hearth-splash: Brackhorn's start-up screen, drawn straight onto the graphics card with KMS (the `drm` crate: Rust
//! talking to the kernel, no C graphics libraries). The first picture on the screen.
//!
//!   hearth-splash [SECONDS] [LINE...]   shows it for SECONDS (default 5), with the lines under the name
//!   hearth-splash until                 the start: on the screen the PC's firmware set up at first, then on the graphics
//!                                       card when its own driver has loaded, until the desktop puts up its own picture
//!                                       (2 minutes at most). The screen is never let go of in between, so it doesn't flash.
//!   hearth-splash desktop SOCKET        behind what a window manager shows, until that's up (wayland.rs)

mod wayland;

use std::os::unix::io::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};

use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{connector, crtc, dumbbuffer::DumbBuffer, framebuffer, Device as ControlDevice, Mode};
use drm::Device;

struct Card(std::fs::File);
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl Device for Card {}
impl ControlDevice for Card {}

/// A 5×7 font: each letter is 7 rows of 5 dots.
fn glyph(c: char) -> [&'static str; 7] {
    match c.to_ascii_uppercase() {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#."],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        '0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
        '1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        '3' => ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        '5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
        '6' => [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."],
        '7' => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
        '8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        '9' => [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."],
        '.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
        ',' => [".....", ".....", ".....", ".....", ".##..", "..#..", ".#..."],
        ':' => [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."],
        '-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
        '(' => ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
        ')' => [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
        '/' => ["....#", "...#.", "...#.", "..#..", ".#...", ".#...", "#...."],
        _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    }
}

struct Picture<'a> {
    px: &'a mut [u8],
    w: usize,
    h: usize,
    pitch: usize,
}

impl Picture<'_> {
    fn set(&mut self, x: usize, y: usize, c: [u8; 3]) {
        if x < self.w && y < self.h {
            let i = y * self.pitch + x * 4;
            // XRGB8888, little-endian: blue, green, red, unused.
            self.px[i] = c[2];
            self.px[i + 1] = c[1];
            self.px[i + 2] = c[0];
            self.px[i + 3] = 0xFF;
        }
    }

    fn text(&mut self, s: &str, x: usize, y: usize, scale: usize, c: [u8; 3]) {
        for (k, ch) in s.chars().enumerate() {
            let g = glyph(ch);
            for (row, line) in g.iter().enumerate() {
                for (col, dot) in line.chars().enumerate() {
                    if dot == '#' {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                self.set(x + (k * 6 + col) * scale + dx, y + row * scale + dy, c);
                            }
                        }
                    }
                }
            }
        }
    }

    fn text_width(s: &str, scale: usize) -> usize {
        s.chars().count() * 6 * scale
    }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

/// Brackhorn's beast (320 x 320, red, green, blue already times how solid it is) and its name (720 x 96, how solid).
const BEAST: &[u8] = include_bytes!("../assets/beast-320.rgba");
const NAME: &[u8] = include_bytes!("../assets/name-720x96.a8");

/// One value of a picture `w` x `h` with `n` values a dot, at a place between its dots; nothing outside it.
fn at(px: &[u8], (w, h, n): (usize, usize, usize), x: f32, y: f32, k: usize) -> f32 {
    let one = |x: i32, y: i32| if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0.0 } else { px[(y as usize * w + x as usize) * n + k] as f32 };
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    (one(x0, y0) * (1.0 - fx) + one(x0 + 1, y0) * fx) * (1.0 - fy) + (one(x0, y0 + 1) * (1.0 - fx) + one(x0 + 1, y0 + 1) * fx) * fy
}

fn draw(p: &mut Picture, lines: &[String]) {
    let (w, h) = (p.w, p.h);
    let (top, bottom) = ([0x0C, 0x09, 0x0B], [0x24, 0x13, 0x0C]);
    let (cx, short) = (w as f32 / 2.0, w.min(h) as f32);
    // the beast, a little over the middle, and the name under it
    let size = short * 0.42;
    let (bx, by) = (cx - size / 2.0, h as f32 * 0.42 - size / 2.0);
    let nw = short * 0.62;
    let nh = nw * 96.0 / 720.0;
    let (nx, ny) = (cx - nw / 2.0, by + size + short * 0.045);
    for y in 0..h {
        let bg = mix(top, bottom, y as f32 / h as f32);
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            // a soft light behind it
            let d = (((fx - cx) / (size * 1.1)).powi(2) + ((fy - by - size * 0.55) / (size * 0.95)).powi(2)).sqrt();
            let mut c = mix(bg, [0x6A, 0x30, 0x12], (1.0 - d).max(0.0).powi(2) * 0.9);
            if fx >= bx && fx < bx + size && fy >= by && fy < by + size {
                let (u, v) = ((fx - bx) * 320.0 / size - 0.5, (fy - by) * 320.0 / size - 0.5);
                let a = at(BEAST, (320, 320, 4), u, v, 3) / 255.0;
                c = [0, 1, 2].map(|i| (at(BEAST, (320, 320, 4), u, v, i) + c[i] as f32 * (1.0 - a)).min(255.0) as u8);
            } else if fx >= nx && fx < nx + nw && fy >= ny && fy < ny + nh {
                c = mix(c, [0xF4, 0xEB, 0xE3], at(NAME, (720, 96, 1), (fx - nx) * 720.0 / nw - 0.5, (fy - ny) * 720.0 / nw - 0.5, 0) / 255.0);
            }
            p.set(x, y, c);
        }
    }
    let small = (h / 240).max(2);
    let mut y = (ny + nh) as usize + 6 * small;
    for l in lines {
        p.text(l, (w.saturating_sub(Picture::text_width(l, small))) / 2, y, small, [0xAB, 0x9F, 0x9B]);
        y += 10 * small;
    }
}

/// The picture on one card's screens: kept for as long as it should be seen (closing the card takes it away).
struct Shown {
    card: Card,
    screens: Vec<Screen>,
}

struct Screen {
    crtc: crtc::Handle,
    fb: framebuffer::Handle,
    _picture: DumbBuffer,
    plug: connector::Handle,
    mode: Mode,
}

impl Shown {
    /// Does another program show something of its own on one of them now?
    fn taken(&self) -> bool {
        self.screens.iter().any(|s| self.card.get_crtc(s.crtc).is_ok_and(|i| i.framebuffer().is_some_and(|f| f != s.fb)))
    }

    /// Puts the picture back on a screen that was left with nothing: a desktop that took it and didn't come up. Not while
    /// another program still has the card (the kernel says no then).
    fn put_back(&self) -> bool {
        let empty: Vec<&Screen> = self.screens.iter().filter(|s| self.card.get_crtc(s.crtc).is_ok_and(|i| i.framebuffer().is_none())).collect();
        if empty.is_empty() || self.card.acquire_master_lock().is_err() {
            return false;
        }
        let done = empty.iter().any(|s| self.card.set_crtc(s.crtc, Some(s.fb), (0, 0), &[s.plug], Some(s.mode)).is_ok());
        let _ = self.card.release_master_lock();
        done
    }
}

/// Draws the picture on every screen connected to a card.
fn show(path: &str, lines: &[String]) -> std::io::Result<Shown> {
    let card = Card(std::fs::OpenOptions::new().read(true).write(true).open(path)?);
    let res = card.resource_handles()?;
    let mut shown = Shown { card, screens: Vec::new() };
    let mut wrong = std::io::Error::other("no screen is connected");
    for con in res.connectors().iter().flat_map(|c| shown.card.get_connector(*c, true)).filter(|i| i.state() == connector::State::Connected).collect::<Vec<_>>() {
        let Some(mode) = con.modes().first().copied() else { continue };
        // The one it's on already (the firmware's choice) when it has one, else a free one it can use.
        let free = |c: &crtc::Handle| !shown.screens.iter().any(|s| s.crtc == *c);
        let now = con.current_encoder().and_then(|e| shown.card.get_encoder(e).ok()).and_then(|e| e.crtc()).filter(free);
        let can = || con.encoders().iter().flat_map(|e| shown.card.get_encoder(*e)).flat_map(|e| res.filter_crtcs(e.possible_crtcs())).find(free);
        let Some(crtc) = now.or_else(can) else { continue };
        let (w, h) = mode.size();
        let one = || -> std::io::Result<(framebuffer::Handle, DumbBuffer)> {
            let mut db = shown.card.create_dumb_buffer((w.into(), h.into()), DrmFourcc::Xrgb8888, 32)?;
            let pitch = db.pitch() as usize;
            {
                let mut map = shown.card.map_dumb_buffer(&mut db)?;
                draw(&mut Picture { px: map.as_mut(), w: w as usize, h: h as usize, pitch }, lines);
            }
            let fb = shown.card.add_framebuffer(&db, 24, 32)?;
            shown.card.set_crtc(crtc, Some(fb), (0, 0), &[con.handle()], Some(mode))?;
            Ok((fb, db))
        };
        match one() {
            Ok((fb, db)) => {
                println!("[hearth-splash] SPLASH-SHOWN {w}x{h} on {path}");
                shown.screens.push(Screen { crtc, fb, _picture: db, plug: con.handle(), mode });
            }
            Err(e) => wrong = e,
        }
    }
    if shown.screens.is_empty() { Err(wrong) } else { Ok(shown) }
}

fn cards() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/dev/dri").into_iter().flatten().flatten().map(|e| e.path().display().to_string()).filter(|p| p.starts_with("/dev/dri/card")).collect();
    v.sort();
    v
}

/// Into this start's log (opened each time: the log's folder moves onto the disk early in the start).
fn note(text: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/run/log/splash.log") {
        let _ = writeln!(f, "[hearth-splash] {text}");
    }
}

/// The start: see the top.
fn until() {
    let begun = Instant::now();
    let mut seen: Vec<(String, u64)> = Vec::new();
    let mut shown: Vec<(String, Shown)> = Vec::new();
    while begun.elapsed() < Duration::from_secs(120) {
        let now = cards();
        // The firmware's screen goes when the card's own driver takes over.
        shown.retain(|(p, _)| now.contains(p));
        if shown.iter().any(|(_, s)| s.taken()) {
            note(&format!("the desktop has the screen after {} ms", begun.elapsed().as_millis()));
            return;
        }
        for (p, s) in &shown {
            if s.put_back() {
                note(&format!("the picture is back on {p} after {} ms: the desktop had the screen and didn't come up", begun.elapsed().as_millis()));
            }
        }
        for p in now {
            // The same name can be another card later (card0 again): told apart by when it was made.
            let made = std::os::unix::fs::MetadataExt::ino(&match std::fs::metadata(&p) {
                Ok(m) => m,
                Err(_) => continue,
            });
            if seen.contains(&(p.clone(), made)) {
                continue;
            }
            match show(&p, &[]) {
                Ok(s) => {
                    seen.push((p.clone(), made));
                    note(&format!("the picture is on {p} after {} ms", begun.elapsed().as_millis()));
                    // Let the desktop have the card whenever it wants; the picture stays until then.
                    let _ = s.card.release_master_lock();
                    shown.retain(|(q, _)| *q != p);
                    shown.push((p, s));
                }
                // Busy: someone else has it already (the desktop). Not ready yet: tried again.
                Err(e) if matches!(e.raw_os_error(), Some(13 | 16)) => seen.push((p, made)),
                Err(_) if begun.elapsed() > Duration::from_secs(20) => seen.push((p, made)),
                Err(_) => {}
            }
        }
        std::thread::sleep(Duration::from_millis(if shown.is_empty() { 40 } else { 150 }));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "until") {
        return until();
    }
    if let (Some("desktop"), Some(socket)) = (args.first().map(String::as_str), args.get(1)) {
        if let Err(e) = wayland::behind(socket) {
            eprintln!("[hearth-splash] {e}");
            std::process::exit(1);
        }
        return;
    }
    let secs: u64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    let lines: Vec<String> = args.iter().skip(1).cloned().collect();
    let Some(card) = cards().into_iter().next() else {
        eprintln!("[hearth-splash] no graphics card to draw on");
        std::process::exit(1);
    };
    match show(&card, &lines) {
        Ok(_shown) => std::thread::sleep(Duration::from_secs(secs)),
        Err(e) => {
            eprintln!("[hearth-splash] {e}");
            std::process::exit(1);
        }
    }
}
