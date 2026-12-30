//! Original Lumen cursor artwork and XCursor writer. No external artwork or theme inheritance.
//! Coordinates use a 24px design grid. Black silhouettes, white rims and round joins
//! remain readable on both light and dark surfaces; hotspots are in that same grid.

use std::{collections::BTreeMap, fs, io, path::Path};
use resvg::{tiny_skia::{Pixmap, Transform}, usvg};
use smithay::input::pointer::CursorIcon;
use xcursor::parser::Image;

pub const NAME: &str = "Lumen";
pub const OWNERSHIP_MARKER: &str = ".lumen-owned-cursor-theme";
pub const SIZES: &[u32] = &[16, 20, 24, 28, 30, 32, 36, 40, 42, 48, 56, 60, 64, 72, 80, 96, 128];
pub const ICONS: &[CursorIcon] = &[
    CursorIcon::Default, CursorIcon::ContextMenu, CursorIcon::Help, CursorIcon::Pointer,
    CursorIcon::Progress, CursorIcon::Wait, CursorIcon::Cell, CursorIcon::Crosshair,
    CursorIcon::Text, CursorIcon::VerticalText, CursorIcon::Alias, CursorIcon::Copy,
    CursorIcon::Move, CursorIcon::NoDrop, CursorIcon::NotAllowed, CursorIcon::Grab,
    CursorIcon::Grabbing, CursorIcon::EResize, CursorIcon::NResize, CursorIcon::NeResize,
    CursorIcon::NwResize, CursorIcon::SResize, CursorIcon::SeResize, CursorIcon::SwResize,
    CursorIcon::WResize, CursorIcon::EwResize, CursorIcon::NsResize, CursorIcon::NeswResize,
    CursorIcon::NwseResize, CursorIcon::ColResize, CursorIcon::RowResize,
    CursorIcon::AllScroll, CursorIcon::ZoomIn, CursorIcon::ZoomOut,
    CursorIcon::DndAsk, CursorIcon::AllResize,
];

// All paths are original Lumen artwork, distributed under the repository's GPL-3.0-or-later.
// Slimmer arrow silhouette; keep its original height, tip/hotspot, canvas size
// and outline weight. Arrow-based badges/progress reuse the same shape.
const ARROW: &str = "M3 2.5 Q3 2 3.4 2.4 L14.1 12.4 Q14.7 13.1 13.9 13.3 L9.6 14 L11.9 20.1 Q12.1 20.8 11.6 21.1 L9.9 22 Q9.4 22.2 9.2 21.6 L6.9 15.5 L3.8 19 Q3 19.8 3 18.6 Z";
const POINTER: &str = "M8 12 V4.2 C8 1.3 11.5 1.3 11.5 4.2 V10.2 C12 8.7 14.5 8.8 14.7 10.6 C15.7 9.4 17.7 10 17.8 11.7 C19.2 10.9 21 12 20.7 14 L20 18 C19.6 20.8 17.7 22 15.3 22 H12.1 C10.2 22 9 21.2 7.8 19.5 L3.6 13.5 C2.1 11.2 4.4 9.6 6 11.1 L8 13 Z";
const GRAB: &str = "M6.8 12 L5.7 7.5 C5 4.9 8.1 4 9 6.5 L10.2 10.5 V4.7 C10.2 2 13.4 2 13.4 4.7 V10 L14.4 5.6 C15 3.1 18.1 4 17.5 6.5 L16.5 11 L18.1 8.3 C19.6 6.2 22 7.8 20.7 10 L18.7 14.2 L18.4 18 C18.2 20.5 16.5 22 14 22 H11.4 C9.4 22 8 21 6.8 19.5 L3.1 14.7 C1.5 12.5 3.7 10.5 5.5 12.3 L7 14 Z";
const GRABBING: &str = "M6 11 V9 C6 6.8 9 6.5 9.4 8.6 C9.6 6.1 12.6 6 13 8.5 C13.6 6.4 16.3 7 16.5 9 C17.5 7.9 20 8.4 20 10.6 V16.5 C20 20 18 22 15 22 H11.5 C9.5 22 8 21 6.5 19.2 L3.5 15.5 C1.8 13.2 3.7 11.2 5.5 12.7 L8 15 V11.5 Z";

fn silhouette(path: &str) -> String {
    format!(r##"<path d="{path}" fill="#151515" stroke="white" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/>"##)
}

/// White halo around a round black line, used consistently for geometric glyphs.
fn line(path: &str) -> String {
    format!(r##"<path d="{path}" fill="none" stroke="white" stroke-width="4" stroke-linejoin="round" stroke-linecap="round"/><path d="{path}" fill="none" stroke="#151515" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>"##)
}

fn rotate(body: String, angle: i32) -> String {
    format!(r#"<g transform="rotate({angle} 12 12)">{body}</g>"#)
}

fn spinner(frame: usize) -> String {
    let angle = frame % 12 * 30;
    format!(r##"<circle cx="12" cy="12" r="7.5" fill="none" stroke="white" stroke-width="4"/><circle cx="12" cy="12" r="7.5" fill="none" stroke="#151515" stroke-width="2"/><path d="M12 4.5 A7.5 7.5 0 0 1 19.5 12" fill="none" stroke="white" stroke-width="2.5" stroke-linecap="round" transform="rotate({angle} 12 12)"/>"##)
}

fn badge(body: &str) -> String {
    format!(r##"<rect x="11.5" y="11.5" width="11" height="11" rx="3" fill="#151515" stroke="white" stroke-width="1.2"/><path d="{body}" fill="none" stroke="white" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"##)
}

pub fn hotspot(icon: CursorIcon) -> (f32, f32) {
    use CursorIcon::*;
    match icon {
        Default | ContextMenu | Help | Progress | Alias | Copy | NoDrop | DndAsk => (3., 2.5),
        Pointer => (9.75, 2.5),
        Grab | Grabbing => (12., 13.),
        ZoomIn | ZoomOut => (10., 10.),
        _ => (12., 12.),
    }
}

pub fn frame_count(icon: CursorIcon) -> usize {
    if matches!(icon, CursorIcon::Wait | CursorIcon::Progress) { 12 } else { 1 }
}

/// Scalable source for previews, compositor buffers and the installable XCursor files.
pub fn svg(icon: CursorIcon, frame: usize) -> String {
    use CursorIcon::*;
    let body = match icon {
        Default => silhouette(ARROW),
        Pointer => silhouette(POINTER),
        Grab => silhouette(GRAB),
        Grabbing => silhouette(GRABBING),
        Wait => spinner(frame),
        Progress => format!(r#"{}<g transform="translate(11 11) scale(.53)">{}</g>"#, silhouette(ARROW), spinner(frame)),
        Text | VerticalText => {
            let ibeam = line("M8 4 H16 M12 4 V20 M8 20 H16");
            if icon == VerticalText { rotate(ibeam, 90) } else { ibeam }
        }
        Crosshair => line("M12 3 V9 M12 15 V21 M3 12 H9 M15 12 H21"),
        Cell => line("M12 4 V20 M4 12 H20"),
        NotAllowed => line("M20 12 A8 8 0 1 1 4 12 A8 8 0 1 1 20 12 M6.4 6.4 L17.6 17.6"),
        NoDrop => format!("{}{}", silhouette(ARROW), badge("M21 17.5 A3.5 3.5 0 1 1 14 17.5 A3.5 3.5 0 1 1 21 17.5 M15 15 L20 20")),
        Help | DndAsk => format!("{}{}", silhouette(ARROW), badge("M15.5 16 C15.5 13.5 20 13.5 20 16 C20 17.5 17.5 17 17.5 18.5 M17.5 20.5 h.01")),
        ContextMenu => format!("{}{}", silhouette(ARROW), badge("M15 15 H20 M15 17.5 H20 M15 20 H19")),
        Copy => format!("{}{}", silhouette(ARROW), badge("M17.5 14.5 V20.5 M14.5 17.5 H20.5")),
        Alias => format!("{}{}", silhouette(ARROW), badge("M15 20 V17 Q15 15 17 15 H20 M18 13.5 L20 15 L18 17")),
        Move | AllResize | AllScroll => line("M12 3 V21 M3 12 H21 M9 6 L12 3 L15 6 M9 18 L12 21 L15 18 M6 9 L3 12 L6 15 M18 9 L21 12 L18 15"),
        EResize | NResize | NeResize | NwResize | SResize | SeResize | SwResize | WResize => {
            // A directional arrow and an edge stop distinguish each of the eight edges.
            let angle = match icon { EResize => 0, SeResize => 45, SResize => 90, SwResize => 135, WResize => 180, NwResize => 225, NResize => 270, _ => 315 };
            rotate(line("M4 8 V16 M5 12 H20 M16 8 L20 12 L16 16"), angle)
        }
        EwResize | NsResize | NeswResize | NwseResize => {
            let angle = match icon { NsResize => 90, NeswResize => -45, NwseResize => 45, _ => 0 };
            rotate(line("M3 12 H21 M7 8 L3 12 L7 16 M17 8 L21 12 L17 16"), angle)
        }
        ColResize | RowResize => {
            let glyph = line("M12 4 V20 M3 12 H8 M6 9 L3 12 L6 15 M16 12 H21 M18 9 L21 12 L18 15");
            if icon == RowResize { rotate(glyph, 90) } else { glyph }
        }
        ZoomIn | ZoomOut => {
            let mut glyph = line("M15 15 L21 21 M17 10 A7 7 0 1 1 3 10 A7 7 0 1 1 17 10 M6.5 10 H13.5");
            if icon == ZoomIn { glyph.push_str(&line("M10 6.5 V13.5")); }
            glyph
        }
        // CursorIcon is non-exhaustive; future shapes retain a usable fallback.
        _ => silhouette(ARROW),
    };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{body}</svg>"#)
}

pub fn render(icon: CursorIcon, size: u32, frame: usize) -> Image {
    let size = size.clamp(8, 256);
    let tree = usvg::Tree::from_str(&svg(icon, frame), &usvg::Options::default())
        .expect("Lumen's embedded cursor SVG must be valid");
    let mut pixmap = Pixmap::new(size, size).unwrap();
    let scale = size as f32 / 24.;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // XCursor stores little-endian premultiplied ARGB words (BGRA bytes), despite
    // the parser's pixels_rgba field name. The compositor's Argb8888 uses these too.
    let mut pixels_rgba = pixmap.take();
    for pixel in pixels_rgba.chunks_exact_mut(4) { pixel.swap(0, 2); }
    let pixels_argb = pixels_rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
    let (x, y) = hotspot(icon);
    Image {
        size, width: size, height: size,
        xhot: (x * scale).floor() as u32, yhot: (y * scale).floor() as u32,
        delay: if frame_count(icon) > 1 { 75 } else { 0 },
        pixels_rgba, pixels_argb,
    }
}

pub fn images(icon: CursorIcon, size: u32) -> Vec<Image> {
    (0..frame_count(icon)).map(|frame| render(icon, size, frame)).collect()
}

/// Canonical names win over conflicting legacy aliases (copy/dnd-ask, move/all-resize).
pub fn aliases() -> BTreeMap<&'static str, &'static str> {
    let mut aliases = BTreeMap::new();
    for icon in ICONS {
        for alias in icon.alt_names() { aliases.entry(*alias).or_insert(icon.name()); }
    }
    // X11 cursor-font names and legacy Qt/GTK cursor hashes.
    for (alias, name) in [
        ("fleur", "move"), ("size_all", "move"), ("up_arrow", "n-resize"),
        ("sb_up_arrow", "n-resize"), ("sb_down_arrow", "s-resize"),
        ("sb_left_arrow", "w-resize"), ("sb_right_arrow", "e-resize"),
        ("draft_large", "default"), ("draft_small", "default"), ("right_ptr", "default"),
        ("pirate", "not-allowed"), ("X_cursor", "not-allowed"),
        ("cross_reverse", "crosshair"), ("diamond_cross", "crosshair"), ("tcross", "crosshair"),
        ("dnd-none", "default"), ("dnd-move", "move"), ("dnd-copy", "copy"),
        ("dnd-link", "alias"), ("dnd-no-drop", "no-drop"),
        ("08e8e1c95fe2fc01f976f1e063a24ccd", "progress"),
        ("3ecb610c1bf2410f44200f48c40d3599", "progress"),
        ("00008160000006810000408080010102", "ns-resize"),
        ("028006030e0e7ebffc7f7070c0600140", "ew-resize"),
        ("c7088f0f3e6c8088236ef8e1e3e70000", "nwse-resize"),
        ("fcf1c3c7cd4491d801f1e1c78f100000", "nesw-resize"),
        ("5c6cd98b3f3ebcb1f9c7f1c204630408", "help"),
        ("d9ce0ab605698f320427677b458ad60b", "help"),
        ("e29285e634086352946a0e7090d73106", "pointer"),
        ("9d800788f1b08800ae810202380a0822", "pointer"),
        ("9081237383d90e509aa00f00170e968f", "move"),
        ("6407b0e94181790501fd1e167b474872", "copy"),
        ("1081e37283d90000800003c07f3ef6bf", "copy"),
        ("3085a0e285430894940527032f8b26df", "alias"),
        ("640fb0e74195791501fd1ed57b41487f", "alias"),
        ("03b6e0fcb3499374a867c041f52298f0", "not-allowed"),
        ("4498f0e0c1937ffe01fd06f973665830", "grabbing"),
    ] { aliases.insert(alias, name); }
    for icon in ICONS { aliases.remove(icon.name()); }
    aliases
}

pub fn encode(images: &[Image]) -> Vec<u8> {
    fn word(out: &mut Vec<u8>, value: u32) { out.extend(value.to_le_bytes()); }
    let mut out = b"Xcur".to_vec();
    for value in [16, 0x10000, images.len() as u32] { word(&mut out, value); }
    let mut offset = 16 + 12 * images.len() as u32;
    for image in images {
        for value in [0xfffd0002, image.size, offset] { word(&mut out, value); }
        offset += 36 + image.pixels_rgba.len() as u32;
    }
    for image in images {
        for value in [36, 0xfffd0002, image.size, 1, image.width, image.height, image.xhot, image.yhot, image.delay] {
            word(&mut out, value);
        }
        out.extend(&image.pixels_rgba);
    }
    out
}

/// Writes an independently usable theme at `directory`, including relative aliases.
/// Each file is replaced atomically so running clients never read a partial XCursor.
pub fn export(directory: &Path, sizes: &[u32]) -> io::Result<()> {
    if sizes.is_empty() || sizes.iter().any(|s| !(8..=256).contains(s)) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "cursor sizes must be 8..=256"));
    }
    let cursors = directory.join("cursors");
    fs::create_dir_all(&cursors)?;
    for icon in ICONS {
        let frames: Vec<_> = sizes.iter().flat_map(|size| images(*icon, *size)).collect();
        let temporary = cursors.join(format!(".{}.new", icon.name()));
        fs::write(&temporary, encode(&frames))?;
        fs::rename(temporary, cursors.join(icon.name()))?;
    }
    for (alias, name) in aliases() {
        let target = cursors.join(alias);
        if fs::read_link(&target).ok().as_deref() == Some(Path::new(name)) { continue; }
        let temporary = cursors.join(format!(".{alias}.new"));
        if temporary.symlink_metadata().is_ok() { fs::remove_file(&temporary)?; }
        std::os::unix::fs::symlink(name, &temporary)?;
        fs::rename(temporary, target)?;
    }
    fs::write(directory.join("index.theme"), "[Icon Theme]\nName=Lumen\nComment=Original rounded monochrome Lumen cursors\nInherits=\n")?;
    fs::write(directory.join(OWNERSHIP_MARKER), b"Lumen cursor theme v1\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn slim_arrow_keeps_full_height_and_configured_size() {
        for size in [24, 48, 96] {
            let image = render(CursorIcon::Default, size, 0);
            assert_eq!((image.width, image.height, image.size), (size, size, size));
            let mut bounds = (size, size, 0, 0);
            for (i, pixel) in image.pixels_rgba.chunks_exact(4).enumerate() {
                if pixel[3] > 32 {
                    let (x, y) = (i as u32 % size, i as u32 / size);
                    bounds = (bounds.0.min(x), bounds.1.min(y), bounds.2.max(x), bounds.3.max(y));
                }
            }
            assert!(bounds.2 - bounds.0 + 1 <= 14 * size / 24, "arrow too wide at {size}");
            assert!(bounds.3 - bounds.1 + 1 >= 20 * size / 24, "arrow height shrunk at {size}");
        }
    }

    #[test]
    fn artwork_is_visible_premultiplied_and_inside_canvas() {
        for icon in ICONS {
            for size in [16, 24, 30, 48, 96] {
                for image in images(*icon, size) {
                    assert!(image.xhot < size && image.yhot < size);
                    if *icon == CursorIcon::Wait {
                        let center = ((size / 2 * size + size / 2) * 4 + 3) as usize;
                        assert_eq!(image.pixels_rgba[center], 0, "wait ring must remain hollow");
                    }
                    assert!(image.pixels_rgba.chunks_exact(4).filter(|p| p[3] > 128).count() > (size * size / 20) as usize, "{icon:?} at {size}");
                    assert!(image.pixels_rgba.chunks_exact(4).any(|p| p[0] > (if size < 24 { 100 } else { 170 }) && p[3] > 170), "missing light rim {icon:?} at {size}");
                    assert!(image.pixels_rgba.chunks_exact(4).any(|p| p[0] < (if size < 24 { 130 } else { 50 }) && p[3] > 200), "missing dark core {icon:?} at {size}");
                    for (i, p) in image.pixels_rgba.chunks_exact(4).enumerate() {
                        assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
                        assert_eq!(p[0], p[1]); assert_eq!(p[1], p[2]);
                        // Any non-transparent pixels on the border indicate clipped geometry.
                        if i % size as usize == 0 || i % size as usize == size as usize - 1 || i < size as usize || i >= (size * (size - 1)) as usize {
                            assert!(p[3] < 180, "clipped {icon:?} at {size}: {i}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn distinct_shapes_and_all_eight_edges() {
        let mut shapes = HashSet::new();
        for icon in [CursorIcon::Default, CursorIcon::Pointer, CursorIcon::Text, CursorIcon::VerticalText,
            CursorIcon::Wait, CursorIcon::Progress, CursorIcon::Move, CursorIcon::Grab, CursorIcon::Grabbing,
            CursorIcon::NotAllowed, CursorIcon::NoDrop, CursorIcon::Cell, CursorIcon::Crosshair,
            CursorIcon::EResize, CursorIcon::NResize, CursorIcon::NeResize, CursorIcon::NwResize,
            CursorIcon::SResize, CursorIcon::SeResize, CursorIcon::SwResize, CursorIcon::WResize,
            CursorIcon::EwResize, CursorIcon::NsResize, CursorIcon::NeswResize, CursorIcon::NwseResize,
            CursorIcon::ColResize, CursorIcon::RowResize, CursorIcon::Copy, CursorIcon::Alias] {
            assert!(shapes.insert(render(icon, 24, 0).pixels_rgba), "duplicate {icon:?}");
        }
    }

    #[test]
    fn hotspots_track_arrow_tip_fingertip_and_text_center() {
        for size in [24, 30, 48, 72] {
            for (icon, expected) in [(CursorIcon::Default, (3., 2.5)), (CursorIcon::Pointer, (9.75, 2.5)), (CursorIcon::Text, (12., 12.))] {
                let image = render(icon, size, 0);
                assert_eq!((image.xhot, image.yhot), ((expected.0 * size as f32 / 24.).floor() as u32, (expected.1 * size as f32 / 24.).floor() as u32));
                let pixel = ((image.yhot * size + image.xhot) * 4) as usize;
                assert!(image.pixels_rgba[pixel + 3] > 100, "hotspot misses {icon:?}");
            }
        }
    }

    #[test]
    fn animation_and_xcursor_roundtrip() {
        for icon in ICONS {
            let frames: Vec<_> = [24, 30, 48].into_iter().flat_map(|size| images(*icon, size)).collect();
            assert_eq!(xcursor::parser::parse_xcursor(&encode(&frames)).unwrap(), frames);
            if frame_count(*icon) > 1 {
                let unique: HashSet<_> = frames.iter().take(12).map(|i| &i.pixels_rgba).collect();
                assert_eq!(unique.len(), 12);
                assert!(frames.iter().all(|i| i.delay == 75 && (i.xhot, i.yhot) == (frames.iter().find(|j| j.size == i.size).unwrap().xhot, frames.iter().find(|j| j.size == i.size).unwrap().yhot)));
            }
        }
    }

    #[test]
    fn exported_theme_and_aliases_parse_without_inheritance() {
        let dir = std::env::temp_dir().join(format!("lumen-cursor-test-{}", std::process::id()));
        export(&dir, &[24, 48]).unwrap();
        // Repeat export covers replacing canonical files and retaining valid relative links.
        export(&dir, &[24, 48]).unwrap();
        assert_eq!(fs::read_to_string(dir.join(OWNERSHIP_MARKER)).unwrap(), "Lumen cursor theme v1\n");
        let index = fs::read_to_string(dir.join("index.theme")).unwrap();
        assert!(index.contains("Name=Lumen\n") && index.contains("Inherits=\n"));
        for name in ICONS.iter().map(|i| i.name()).chain(aliases().keys().copied()) {
            let data = fs::read(dir.join("cursors").join(name)).unwrap();
            let parsed = xcursor::parser::parse_xcursor(&data).unwrap();
            assert!(parsed.iter().any(|i| i.size == 24));
            assert!(parsed.iter().any(|i| i.size == 48));
        }
        assert_eq!(aliases()["fleur"], "move");
        assert!(!aliases().contains_key("copy"));
        assert!(!aliases().contains_key("move"));
        assert!(export(&dir, &[]).is_err());
        assert!(export(&dir, &[0]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
