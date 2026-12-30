//! What Cadence remembers between runs: liked songs, the user's playlists,
//! recently played songs, downloaded files and settings.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A song on YouTube Music.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub artist_id: String,
    pub album: String,
    pub album_id: String,
    pub duration: u32,
    pub art: String,
}

/// An album, artist or playlist tile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub art: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub format: String,
    /// A `--cookies-from-browser` spec, for when YouTube asks to sign in.
    pub cookies: Option<String>,
    pub volume: f32,
    /// Keep playing similar songs when the queue runs out.
    pub autoplay: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { folder: music_dir().join("Cadence"), format: "m4a".into(), cookies: None, volume: 0.8, autoplay: true }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Download {
    pub track: Track,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub liked: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub recent: Vec<Track>,
    pub recent_cards: Vec<Card>,
    pub downloads: Vec<Download>,
    pub searches: Vec<String>,
    pub settings: Settings,
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("lumen-cadence")
}

pub fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("lumen-cadence")
}

/// The XDG music folder, or ~/Music.
pub fn music_dir() -> PathBuf {
    let home = home();
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    dirs.lines()
        .find_map(|line| {
            let value = line.trim().strip_prefix("XDG_MUSIC_DIR=")?.trim().trim_matches('"');
            Some(PathBuf::from(value.replace("$HOME", &home.to_string_lossy())))
        })
        .filter(|dir| dir.is_absolute() && *dir != home)
        .unwrap_or_else(|| home.join("Music"))
}

const RECENT: usize = 60;

impl Library {
    fn path() -> PathBuf {
        data_dir().join("library.json")
    }

    pub fn load() -> Library {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Writes atomically so a crash never leaves a half-written library.
    pub fn save(&self) {
        let path = Self::path();
        let _ = std::fs::create_dir_all(data_dir());
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string(self)
            && std::fs::write(&tmp, json).is_ok()
        {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.liked.iter().any(|t| t.id == id)
    }

    /// Likes or unlikes; returns whether it is now liked.
    pub fn toggle_like(&mut self, track: &Track) -> bool {
        if let Some(i) = self.liked.iter().position(|t| t.id == track.id) {
            self.liked.remove(i);
            false
        } else {
            self.liked.insert(0, track.clone());
            true
        }
    }

    pub fn played(&mut self, track: &Track) {
        self.recent.retain(|t| t.id != track.id);
        self.recent.insert(0, track.clone());
        self.recent.truncate(RECENT);
    }

    pub fn searched(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.searches.retain(|q| !q.eq_ignore_ascii_case(query));
        self.searches.insert(0, query.to_string());
        self.searches.truncate(8);
    }

    pub fn visited(&mut self, card: &Card) {
        self.recent_cards.retain(|c| !(c.id == card.id && c.kind == card.kind));
        self.recent_cards.insert(0, card.clone());
        self.recent_cards.truncate(12);
    }

    /// The downloaded file for a song, if it is still there.
    pub fn local_file(&self, id: &str) -> Option<PathBuf> {
        self.downloads.iter().find(|d| d.track.id == id).map(|d| d.path.clone()).filter(|p| p.is_file())
    }

    pub fn new_playlist(&mut self) -> usize {
        let mut n = self.playlists.len() + 1;
        while self.playlists.iter().any(|p| p.name == format!("My Playlist #{n}")) {
            n += 1;
        }
        self.playlists.push(Playlist { name: format!("My Playlist #{n}"), tracks: Vec::new() });
        self.playlists.len() - 1
    }

    /// Adds a song to a playlist unless it's already in it; returns whether it was added.
    pub fn add_to_playlist(&mut self, index: usize, track: &Track) -> bool {
        let Some(list) = self.playlists.get_mut(index) else { return false };
        if list.tracks.iter().any(|t| t.id == track.id) {
            return false;
        }
        list.tracks.push(track.clone());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str) -> Track {
        Track { id: id.into(), title: id.into(), ..Default::default() }
    }

    #[test]
    fn likes_toggle_and_recent_dedupes() {
        let mut lib = Library::default();
        assert!(lib.toggle_like(&t("a")));
        assert!(lib.is_liked("a"));
        assert!(!lib.toggle_like(&t("a")));
        lib.played(&t("a"));
        lib.played(&t("b"));
        lib.played(&t("a"));
        assert_eq!(lib.recent.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn playlists_get_unique_names_and_no_duplicates() {
        let mut lib = Library::default();
        let a = lib.new_playlist();
        let b = lib.new_playlist();
        assert_ne!(lib.playlists[a].name, lib.playlists[b].name);
        assert!(lib.add_to_playlist(a, &t("x")));
        assert!(!lib.add_to_playlist(a, &t("x")));
    }

    #[test]
    fn old_files_load_with_defaults() {
        let lib: Library = serde_json::from_str(r#"{"liked":[{"id":"x"}]}"#).unwrap();
        assert_eq!(lib.liked[0].id, "x");
        assert_eq!(lib.settings.format, "m4a");
    }
}
