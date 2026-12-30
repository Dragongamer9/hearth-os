//! Steam keeps native and Flatpak game icons in different per-user directories.
use std::path::{Path, PathBuf};

/// Steam tags its own client windows with this ID, so they are not a game.
pub const STEAM_CLIENT: u32 = 769;

pub fn game_id(class: &str) -> Option<&str> {
    class.strip_prefix("steam_app_").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn shortcut_matches(exec: &str, game: &str) -> bool {
    ["steam://rungameid/", "steam://run/"].iter().any(|prefix| {
        exec.split(prefix).skip(1).any(|tail| tail.split(|c: char| !c.is_ascii_digit()).next() == Some(game))
    })
}

pub fn icon(game: &str) -> Option<String> {
    let home = crate::config::home();
    let mut data = super::apps::data_dirs();
    data.insert(0, home.join(".var/app/com.valvesoftware.Steam/data"));
    let mut steam = vec![home.join(".local/share/Steam"), home.join(".steam/steam"), home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam")];
    steam.extend(data.iter().map(|p| p.join("Steam")));
    find(game, &data, &steam).map(|p| p.to_string_lossy().into_owned())
}

fn find(game: &str, data: &[PathBuf], steam: &[PathBuf]) -> Option<PathBuf> {
    if game.is_empty() || !game.bytes().all(|b| b.is_ascii_digit()) { return None; }
    // Prefer the actual game icon, including Steam Flatpak's private icon theme.
    for size in ["512x512", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32", "16x16"] {
        for root in data {
            let p = root.join(format!("icons/hicolor/{size}/apps/steam_icon_{game}.png"));
            if p.is_file() { return Some(p); }
        }
    }
    for root in steam {
        let cache = root.join("appcache/librarycache");
        for p in [cache.join(format!("{game}_icon.jpg")), cache.join(game).join("icon.png")] {
            if p.is_file() { return Some(p); }
        }
        // Current Steam uses a hash-named square icon in the app's cache folder.
        // Avoid substituting a banner, cover or transparent wordmark for the icon.
        let mut entries: Vec<_> = std::fs::read_dir(cache.join(game)).into_iter().flatten().flatten().map(|e| e.path()).collect();
        entries.sort();
        if let Some(p) = entries.into_iter().find(|p| square_icon(p)) { return Some(p); }
    }
    None
}
fn square_icon(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { return false };
    stem.len() == 40 && stem.bytes().all(|b| b.is_ascii_hexdigit())
        && image::image_dimensions(path).is_ok_and(|(w, h)| w == h && (16..=1024).contains(&w))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steam_ids_and_shortcuts_match_exactly() {
        assert_eq!(game_id("steam_app_250900"), Some("250900"));
        assert_eq!(game_id("steam_app_../../etc"), None);
        assert!(shortcut_matches("flatpak run com.valvesoftware.Steam steam://rungameid/250900", "250900"));
        assert!(!shortcut_matches("steam steam://rungameid/250900", "2509"));
        assert!(shortcut_matches("steam steam://run/250900//", "250900"));
    }
    #[test]
    fn flatpak_icon_and_cached_game_artwork_are_found_without_a_shortcut() {
        let root = std::env::temp_dir().join(format!("lumen-game-icons-{}", std::process::id()));
        let data = root.join("flatpak/data");
        let theme = data.join("icons/hicolor/96x96/apps/steam_icon_250900.png");
        std::fs::create_dir_all(theme.parent().unwrap()).unwrap();
        image::RgbaImage::new(96, 96).save(&theme).unwrap();
        assert_eq!(find("250900", &[data.clone()], &[]), Some(theme));
        let steam = root.join("Steam");
        let cache = steam.join("appcache/librarycache/250900");
        std::fs::create_dir_all(&cache).unwrap();
        let icon = cache.join("0123456789abcdef0123456789abcdef01234567.jpg");
        image::RgbImage::new(32, 32).save(&icon).unwrap();
        image::RgbImage::new(460, 215).save(cache.join("library_header.jpg")).unwrap();
        assert_eq!(find("250900", &[], &[steam]), Some(icon));
        assert_eq!(find("../250900", &[data], &[]), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
