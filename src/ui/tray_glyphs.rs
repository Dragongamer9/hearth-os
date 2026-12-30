//! Hand-drawn monochrome tray glyphs for apps that only ship a full-colour icon, drawn
//! the way Steam's tray logo is: one solid shape with the details cut out of it. They
//! are tinted to the taskbar text colour like any other symbolic icon.

use resvg::{tiny_skia::Pixmap, usvg};

const VLC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#fff" d="M10.6 2h2.8a.8.8 0 0 1 .77.6L15 6H9l.83-3.4A.8.8 0 0 1 10.6 2zM8.5 8h7l1.05 4.2h-9.1zM7.4 14.2h9.2l1.2 4.8h2.2a1.2 1.2 0 0 1 1.2 1.2v1.1a1.2 1.2 0 0 1-1.2 1.2H4a1.2 1.2 0 0 1-1.2-1.2v-1.1A1.2 1.2 0 0 1 4 19h2.2z"/></svg>"##;

const STICKIES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#fff" fill-rule="evenodd" d="M5 3h14a2 2 0 0 1 2 2v9.5L14.5 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zm2 4.5v1.8h10V7.5zm0 4v1.8h10v-1.8zm0 4v1.8h5v-1.8zM14.5 21v-4.5a2 2 0 0 1 2-2H21z"/></svg>"##;

/// The glyph drawn for the tray item with this icon name or app id, if Lumen has one.
pub fn svg_for(name: &str) -> Option<&'static str> {
    let stem = name.rsplit('/').next().unwrap_or(name);
    let stem = stem.split('.').filter(|part| !matches!(*part, "svg" | "png")).last().unwrap_or(stem);
    let stem = stem.to_ascii_lowercase();
    let base = stem
        .trim_end_matches("-symbolic")
        .trim_end_matches("-tray")
        .trim_end_matches("-panel")
        .trim_end_matches("_tray_mono");
    match base {
        "vlc" | "videolan" | "org.videolan.vlc" => Some(VLC),
        "betterstickies" | "stickies" | "sticky-notes" | "com.betterstickies.betterstickies" => Some(STICKIES),
        _ => None,
    }
}

/// Whether the icon this tray item sends is already a glyph: its details are transparent
/// cut-outs, so only its shape needs drawing. Fluxer's logo works this way, and its
/// unread dot (drawn apart from the logo by a transparent ring) stays visible.
/// `id` is the lowercased item id; Electron apps send `<name>_status_icon_<n>`.
pub fn draws_own_shape(id: &str) -> bool {
    id.starts_with("fluxer")
}

/// [`svg_for`] rasterised to `px`×`px`.
pub fn glyph(name: &str, px: u32) -> Option<Pixmap> {
    let tree = usvg::Tree::from_str(svg_for(name)?, &usvg::Options::default()).ok()?;
    let mut out = Pixmap::new(px, px)?;
    let s = px as f32 / tree.size().width().max(tree.size().height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut out.as_mut());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_apps_get_a_glyph_by_name_or_id() {
        for name in ["vlc", "VLC", "org.videolan.VLC", "/usr/share/icons/hicolor/48x48/apps/vlc.png", "com.betterstickies.BetterStickies"] {
            assert!(svg_for(name).is_some(), "{name}");
        }
        assert!(svg_for("steam_tray_mono").is_none() && svg_for("").is_none());
    }

    #[test]
    fn fluxer_is_drawn_from_its_own_icon_shape() {
        assert!(draws_own_shape("fluxer_status_icon_1"));
        assert!(!draws_own_shape("steam") && !draws_own_shape(""));
    }

    #[test]
    fn glyphs_render_as_one_colour_with_cutouts() {
        let pm = glyph("vlc", 24).unwrap();
        let opaque = pm.data().chunks_exact(4).filter(|p| p[3] == 255).count();
        assert!(opaque > 100);
        assert!(pm.data().chunks_exact(4).all(|p| p[0] == p[3] && p[1] == p[3] && p[2] == p[3]));
        // The stripe between the tip and middle of the cone is cut out.
        assert_eq!(pm.pixel(12, 7).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(12, 4).unwrap().alpha(), 255);
    }
}
