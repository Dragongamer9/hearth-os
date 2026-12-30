//! Terminal colours, derived from the palette Lumen exports.

use alacritty_terminal::vte::ansi::Rgb;

#[derive(Clone)]
pub struct Palette {
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    pub ansi: [Rgb; 16],
}

fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    })
}

const fn rgb(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

impl Palette {
    /// Reads `~/.local/state/lumen/colors.json`, falling back to built-in colours.
    pub fn load() -> Palette {
        let mut p = Palette {
            background: rgb(0x141218),
            foreground: rgb(0xe6e0e9),
            cursor: rgb(0xd0bcff),
            selection: rgb(0x4f378b),
            ansi: [
                rgb(0x1d1b20), rgb(0xf2b8b5), rgb(0xa8d5a2), rgb(0xf0d58c),
                rgb(0xa8c7fa), rgb(0xd0bcff), rgb(0x9fd8d8), rgb(0xcac4d0),
                rgb(0x49454f), rgb(0xffb4ab), rgb(0xc3efbc), rgb(0xffe6a8),
                rgb(0xd3e3fd), rgb(0xeaddff), rgb(0xbdf2f2), rgb(0xf4eff4),
            ],
        };
        let dir = std::env::var_os("XDG_STATE_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state"));
        let Ok(text) = std::fs::read_to_string(dir.join("lumen/colors.json")) else {
            return p;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            return p;
        };
        let get = |k: &str| json.get(k).and_then(|v| v.as_str()).and_then(hex);
        if let Some(c) = get("surface") {
            p.background = c;
        }
        if let Some(c) = get("on_surface") {
            p.foreground = c;
        }
        if let Some(c) = get("primary") {
            p.cursor = c;
            // Tint blue/magenta towards the accent so the palette feels of a piece.
            p.ansi[4] = mix(p.ansi[4], c, 0.35);
            p.ansi[5] = mix(p.ansi[5], c, 0.35);
        }
        if let Some(c) = get("primary_container") {
            p.selection = c;
        }
        if let Some(c) = get("surface_container_highest") {
            p.ansi[0] = c;
        }
        if let Some(c) = get("outline") {
            p.ansi[8] = c;
        }
        p
    }

    /// Colour for a 256-colour index.
    pub fn indexed(&self, i: u8) -> Rgb {
        match i {
            0..=15 => self.ansi[i as usize],
            16..=231 => {
                let i = i - 16;
                let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                Rgb {
                    r: level(i / 36),
                    g: level((i / 6) % 6),
                    b: level(i % 6),
                }
            }
            _ => {
                let v = 8 + (i - 232) * 10;
                Rgb { r: v, g: v, b: v }
            }
        }
    }
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
    }
}
