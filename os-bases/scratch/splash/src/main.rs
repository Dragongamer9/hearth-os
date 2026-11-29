//! hearth-splash: Hearth's start-up screen, drawn straight onto the graphics card with KMS (the `drm` crate: Rust
//! talking to the kernel, no C graphics libraries). The first picture Hearth from scratch puts on a screen.
//!
//!   hearth-splash [SECONDS] [LINE...]   shows it for SECONDS (default 5), with the lines under the name

use std::os::unix::io::{AsFd, BorrowedFd};

use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{connector, Device as ControlDevice};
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

/// The flame: a teardrop in Hearth's orange with a warm yellow heart.
fn inside_flame(x: f32, y: f32) -> f32 {
    // x, y around the flame's middle, height about 1. A circle at the bottom drawn up to a point.
    let yy = y + 0.25;
    let r = if yy > 0.0 { 0.38 * (1.0 - (yy / 0.95)).max(0.0).powf(0.8) } else { 0.38 * (1.0 - (yy / 0.38).powi(2)).max(0.0).sqrt() };
    if r > 1e-3 && x.abs() <= r { 1.0 - x.abs() / r } else { 0.0 }
}

fn draw(p: &mut Picture, lines: &[String]) {
    let (w, h) = (p.w, p.h);
    let (top, bottom) = ([0x10, 0x0F, 0x0E], [0x2A, 0x18, 0x0C]);
    let (flame, heart) = ([0xF0, 0x8C, 0x3C], [0xFF, 0xD0, 0x80]);
    let cx = w as f32 / 2.0;
    let fy = h as f32 * 0.36;
    let fs = h as f32 * 0.22;
    for y in 0..h {
        let bg = mix(top, bottom, y as f32 / h as f32);
        for x in 0..w {
            // A soft glow round the flame.
            let d = (((x as f32 - cx) / fs).powi(2) + ((y as f32 - fy) / fs).powi(2)).sqrt();
            let mut c = mix(bg, [0x5A, 0x30, 0x14], (1.0 - d / 2.2).max(0.0).powi(2));
            let f = inside_flame((x as f32 - cx) / fs, (fy - y as f32) / fs);
            if f > 0.0 {
                let inner = inside_flame((x as f32 - cx) / (fs * 0.55), (fy - y as f32 - fs * 0.18) / (fs * 0.55));
                c = if inner > 0.0 { mix(flame, heart, inner * 1.4) } else { flame };
            }
            p.set(x, y, c);
        }
    }
    let scale = (h / 80).max(4);
    let name = "HEARTH";
    let ty = (fy + fs * 0.75) as usize;
    p.text(name, (w - Picture::text_width(name, scale)) / 2, ty, scale, [0xEC, 0xE6, 0xDE]);
    let small = (scale / 3).max(2);
    let mut y = ty + 9 * scale;
    for l in lines {
        p.text(l, (w.saturating_sub(Picture::text_width(l, small))) / 2, y, small, [0x9C, 0x93, 0x88]);
        y += 10 * small;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let secs: u64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    let mut lines: Vec<String> = args.iter().skip(1).cloned().collect();
    if lines.is_empty() {
        lines.push("FROM SCRATCH".into());
    }
    let card = match std::fs::OpenOptions::new().read(true).write(true).open("/dev/dri/card0") {
        Ok(f) => Card(f),
        Err(e) => {
            eprintln!("[hearth-splash] no graphics card to draw on (/dev/dri/card0: {e})");
            std::process::exit(1);
        }
    };
    let run = || -> std::io::Result<(u32, u32)> {
        let res = card.resource_handles()?;
        let con = res.connectors().iter().flat_map(|c| card.get_connector(*c, true)).find(|i| i.state() == connector::State::Connected).ok_or(std::io::Error::other("no screen is connected"))?;
        let mode = *con.modes().first().ok_or(std::io::Error::other("the screen has no modes"))?;
        let crtc = res.crtcs().first().copied().ok_or(std::io::Error::other("no display controller"))?;
        let (w, h) = mode.size();
        let mut db = card.create_dumb_buffer((w.into(), h.into()), DrmFourcc::Xrgb8888, 32)?;
        let pitch = db.pitch() as usize;
        {
            let mut map = card.map_dumb_buffer(&mut db)?;
            let mut pic = Picture { px: map.as_mut(), w: w as usize, h: h as usize, pitch };
            draw(&mut pic, &lines);
        }
        let fb = card.add_framebuffer(&db, 24, 32)?;
        card.set_crtc(crtc, Some(fb), (0, 0), &[con.handle()], Some(mode))?;
        println!("[hearth-splash] SPLASH-SHOWN {w}x{h}");
        std::thread::sleep(std::time::Duration::from_secs(secs));
        Ok((w as u32, h as u32))
    };
    if let Err(e) = run() {
        eprintln!("[hearth-splash] {e}");
        std::process::exit(1);
    }
}
