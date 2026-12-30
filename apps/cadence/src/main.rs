//! Cadence: a music streaming app in the spirit of Spotify that plays from
//! YouTube Music. Search, browse albums, artists and playlists, like songs,
//! build playlists, queue and shuffle, and optionally download.
//!
//! The heavy lifting happens in service.py (ytmusicapi for browsing, yt-dlp to
//! find the audio stream), which stays running so every request is warm.
//! Audio goes ffmpeg → pw-cat, like Lumen Music.

mod audio;
mod icons;
mod library;
mod service;
mod tray;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use icons::Icon;
use library::{Card, Download, Library, Track};
use lumen_app::{
    Align, App, AppPalette, BTN_LEFT, BTN_RIGHT, Canvas, Color, Ctx, Editor, Fonts, KeyEvent, Keysym, Pointer, Symbol,
    Weight,
};
use serde::Deserialize;
use serde_json::json;
use service::{ArtQueue, Service};
use tiny_skia::{IntSize, Pixmap};

const SIDEBAR_W: f32 = 240.0;
const SIDEBAR_COMPACT: f32 = 72.0;
const TOP_H: f32 = 64.0;
const BAR_H: f32 = 92.0;
const ROW_H: f32 = 56.0;
/// How many songs at the top of an opened page or search get looked up ahead of a click.
const PREFETCH_PAGE: usize = 8;
const PAD: f32 = 24.0;
const GAP: f32 = 20.0;
const MIN_CARD: f32 = 148.0;
const SCOPES: [(&str, &str); 5] = [("All", "all"), ("Songs", "songs"), ("Artists", "artists"), ("Albums", "albums"), ("Playlists", "playlists")];
const FORMATS: [&str; 3] = ["m4a", "mp3", "opus"];

// ------------------------------------------------------------------ model

#[derive(Clone, Debug, Default, Deserialize, serde::Serialize)]
#[serde(default)]
struct Collection {
    kind: String,
    id: String,
    title: String,
    subtitle: String,
    art: String,
    artist_id: String,
    all_songs: String,
    tracks: Vec<Track>,
    /// A playlist's first page; the rest is still to come.
    more: bool,
    albums: Vec<Card>,
    singles: Vec<Card>,
    related: Vec<Card>,
}

#[derive(Clone, Debug, Default, Deserialize, serde::Serialize)]
#[serde(default)]
struct Section {
    title: String,
    songs: Vec<Track>,
    cards: Vec<Card>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Results {
    songs: Vec<Track>,
    artists: Vec<Card>,
    albums: Vec<Card>,
    playlists: Vec<Card>,
}

enum Remote {
    Loading,
    Ready(Box<Collection>),
    Failed(String),
}

#[derive(Clone, PartialEq, Debug)]
enum Page {
    Home,
    Search,
    Liked,
    Downloads,
    Queue,
    Settings,
    Playlist(usize),
    Remote(String, String),
}

struct View {
    page: Page,
    scroll: f32,
}

#[derive(PartialEq)]
enum Status {
    Idle,
    Loading,
    Done,
    Failed(String),
}

struct Search {
    field: Editor,
    focused: bool,
    scope: usize,
    /// Bumped on every edit; a debounced search only runs if it's still current.
    typed: u64,
    /// Bumped for every search sent; stale answers are dropped.
    sent: u64,
    query: String,
    status: Status,
    results: Results,
    cache: HashMap<(String, usize), Results>,
}

enum Setup {
    Ready,
    Missing,
    Installing,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Repeat {
    Off,
    All,
    One,
}

enum Art {
    Loading,
    Ready(Pixmap),
    Missing,
}

/// Where a list of songs on screen comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum List {
    Search,
    Home(usize),
    Page,
    Queue,
    Recent,
}

/// Where a row of tiles on screen comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cards {
    Home(usize),
    Artists,
    Albums,
    Playlists,
    PageAlbums,
    PageSingles,
    PageRelated,
    Recent,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Blank,
    Dismiss,
    Home,
    SearchNav,
    Liked,
    Downloads,
    Settings,
    Playlist(usize),
    NewPlaylist,
    Back,
    Field,
    ClearField,
    Scope(usize),
    RecentSearch(usize),
    Row(List, usize),
    RowLike(List, usize),
    RowMore(List, usize),
    RowArtist(List, usize),
    RowAlbum(List, usize),
    SongCard(List, usize),
    Card(Cards, usize),
    TopResult,
    PlayAll,
    ShuffleAll,
    DownloadAll,
    Save,
    Rename,
    Delete,
    HeaderArtist,
    OpenFolder,
    Radio,
    PlayPause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Seek,
    Volume,
    Mute,
    LikeNow,
    QueueBtn,
    DownloadNow,
    NowTitle,
    NowArtist,
    MenuItem(usize),
    Scrollbar,
    Install,
    Format(usize),
    Folder,
    Cookies,
    Autoplay,
    RetryHome,
}

#[derive(Clone)]
enum Action {
    PlayNext,
    AddToQueue,
    Radio,
    Like,
    Download,
    Artist,
    Album,
    AddTo(usize),
    NewPlaylistWith,
    RemoveFromPlaylist(usize, usize),
    RemoveFromQueue(usize),
    Header,
}

struct Menu {
    x: f32,
    y: f32,
    track: Track,
    items: Vec<(String, Action)>,
}

struct Cadence {
    tray: tray::Tray,
    palette: AppPalette,
    fonts: Arc<Fonts>,
    service: Arc<Service>,
    lib: Library,
    downloaded: HashSet<String>,
    setup: Setup,
    stack: Vec<View>,
    search: Search,
    home: Option<Result<Vec<Section>, String>>,
    home_loading: bool,
    remote: HashMap<(String, String), Remote>,
    greeting: String,

    // Playback.
    queue: Vec<Track>,
    pos: usize,
    unshuffled: Option<Vec<Track>>,
    shuffle: bool,
    repeat: Repeat,
    playing: bool,
    loading: bool,
    playback: Option<audio::Playback>,
    source: Option<(String, audio::Source)>,
    generation: u64,
    base: f64,
    clock: Option<Instant>,
    duration: f64,
    retried: bool,
    radio_seed: String,
    volume: Arc<AtomicU32>,
    muted: bool,
    prefetched: HashSet<String>,
    /// Songs the audio cache has been asked for this run.
    cache_asked: HashSet<String>,

    downloads: HashMap<String, f32>,
    /// The downloaded songs, newest first, as a list rows can point into.
    offline: Vec<Track>,

    // Interface.
    art: RefCell<HashMap<String, Art>>,
    art_queue: Arc<ArtQueue>,
    hits: RefCell<Vec<(f32, f32, f32, f32, Hit)>>,
    content: Cell<(f32, f32, f32, f32)>,
    content_h: Cell<f32>,
    seek_track: Cell<(f32, f32)>,
    volume_track: Cell<(f32, f32)>,
    hover: Option<Hit>,
    mouse: (f32, f32),
    menu: Option<Menu>,
    renaming: Option<Editor>,
    scrubbing: Option<f64>,
    dragging_volume: bool,
    toast: Option<(String, Instant)>,
    ticking: bool,
    phase: f32,
    /// Drives the now-playing bars from the clock, so they move smoothly.
    started_at: Instant,
    /// Whether the now-playing bars were on screen last frame.
    bars_visible: Cell<bool>,
    /// The scrollbar thumb, and a drag of it: (pointer y, scroll) at the start.
    thumb: Cell<Option<(f32, f32, f32, f32)>>,
    dragging_thumb: Option<(f32, f32)>,
    browsers: Vec<(String, String)>,
}

fn fmt_time(t: f64) -> String {
    let t = t.max(0.0) as u64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}

fn total_time(tracks: &[Track]) -> String {
    let secs: u64 = tracks.iter().map(|t| t.duration as u64).sum();
    let (h, m) = (secs / 3600, (secs / 60) % 60);
    if h > 0 { format!("{h} hr {m} min") } else { format!("{m} min") }
}

fn songs(n: usize) -> String {
    if n == 1 { "1 song".into() } else { format!("{n} songs") }
}

fn greeting() -> String {
    let hour = Command::new("date")
        .arg("+%H")
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok())
        .unwrap_or(12);
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
    .into()
}

fn home_cache() -> PathBuf {
    library::cache_dir().join("home.json")
}

fn save_page(c: &Collection) {
    if c.id.is_empty() {
        return;
    }
    let path = page_cache(&c.kind, &c.id);
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let _ = std::fs::write(&path, serde_json::to_string(c).unwrap_or_default());
}

/// Where an album, artist or playlist page is kept between runs.
fn page_cache(kind: &str, id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    library::cache_dir().join("pages").join(format!("{kind}-{safe}.json"))
}

/// A song's audio saved by the helper's cache, marked as just used.
fn cached_audio(id: &str) -> Option<PathBuf> {
    let dir = library::cache_dir().join("audio");
    ["webm", "m4a", "opus", "mp4", "mp3", "ogg"].iter().map(|ext| dir.join(format!("{id}.{ext}"))).find(|p| p.is_file()).inspect(|p| {
        // The cache drops the least recently used songs first.
        if let Ok(f) = std::fs::File::options().append(true).open(p) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
    })
}

/// A song's first seconds, saved ahead of a click by the helper.
fn intro_audio(id: &str) -> Option<PathBuf> {
    Some(library::cache_dir().join("intro").join(format!("{id}.mka"))).filter(|p| p.is_file()).inspect(|p| {
        if let Ok(f) = std::fs::File::options().append(true).open(p) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
    })
}

impl Cadence {
    // ----------------------------------------------------------- helpers

    fn view(&self) -> &View {
        self.stack.last().unwrap()
    }

    fn page(&self) -> &Page {
        &self.view().page
    }

    fn current(&self) -> Option<&Track> {
        self.queue.get(self.pos)
    }

    fn position(&self) -> f64 {
        let t = self.base + self.clock.map_or(0.0, |c| c.elapsed().as_secs_f64());
        if self.duration > 0.0 { t.min(self.duration) } else { t }
    }

    fn level(&self) -> f32 {
        self.lib.settings.volume
    }

    fn collection(&self, page: &Page) -> Option<&Collection> {
        match page {
            Page::Remote(kind, id) => match self.remote.get(&(kind.clone(), id.clone())) {
                Some(Remote::Ready(c)) => Some(c),
                _ => None,
            },
            _ => None,
        }
    }

    /// The songs behind a list on screen.
    fn tracks(&self, list: List) -> &[Track] {
        match list {
            List::Search => &self.search.results.songs,
            List::Home(i) => match &self.home {
                Some(Ok(sections)) => sections.get(i).map_or(&[][..], |s| &s.songs),
                _ => &[],
            },
            List::Queue => &self.queue,
            List::Recent => &self.lib.recent,
            List::Page => match self.page() {
                Page::Liked => &self.lib.liked,
                Page::Playlist(i) => self.lib.playlists.get(*i).map_or(&[][..], |p| &p.tracks),
                Page::Remote(..) => self.collection(self.page()).map_or(&[][..], |c| &c.tracks),
                Page::Downloads => &self.offline,
                _ => &[],
            },
        }
    }

    /// Re-reads which songs are on disk.
    fn refresh_offline(&mut self) {
        self.lib.downloads.retain(|d| d.path.is_file());
        self.offline = self.lib.downloads.iter().map(|d| d.track.clone()).collect();
        self.downloaded = self.offline.iter().map(|t| t.id.clone()).collect();
    }

    fn cards(&self, cards: Cards) -> &[Card] {
        let page = self.collection(self.page());
        match cards {
            Cards::Home(i) => match &self.home {
                Some(Ok(sections)) => sections.get(i).map_or(&[][..], |s| &s.cards),
                _ => &[],
            },
            Cards::Artists => &self.search.results.artists,
            Cards::Albums => &self.search.results.albums,
            Cards::Playlists => &self.search.results.playlists,
            Cards::PageAlbums => page.map_or(&[][..], |c| &c.albums),
            Cards::PageSingles => page.map_or(&[][..], |c| &c.singles),
            Cards::PageRelated => page.map_or(&[][..], |c| &c.related),
            Cards::Recent => &self.lib.recent_cards,
        }
    }

    fn save(&mut self) {
        self.lib.save();
        self.cache_library();
    }

    /// Saves the first seconds of liked and playlist songs in the
    /// background, so they start instantly. Each song is asked for once per run.
    fn cache_library(&mut self) {
        if !matches!(self.setup, Setup::Ready) {
            return;
        }
        let ids: Vec<String> = self
            .lib
            .liked
            .iter()
            .chain(self.lib.playlists.iter().flat_map(|p| p.tracks.iter()))
            .take(2000)
            .map(|t| t.id.clone())
            .filter(|id| self.cache_asked.insert(id.clone()))
            .filter(|id| !self.downloaded.contains(id) && cached_audio(id).is_none() && intro_audio(id).is_none())
            .collect();
        if !ids.is_empty() {
            self.service.tell(json!({"op": "intro", "videos": ids, "idle": true}));
        }
    }

    /// Saves the whole of a song that's been played, so it replays instantly.
    fn cache_now(&mut self, ids: Vec<String>) {
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|id| !self.downloaded.contains(id) && cached_audio(id).is_none())
            .inspect(|id| {
                self.cache_asked.insert(id.clone());
            })
            .collect();
        if !ids.is_empty() {
            self.service.tell(json!({"op": "cache", "videos": ids}));
        }
    }

    fn toast(&mut self, text: impl Into<String>, ctx: &mut Ctx<Self>) {
        let at = Instant::now();
        self.toast = Some((text.into(), at));
        ctx.after(Duration::from_millis(2600), move |app: &mut Cadence, ctx| {
            if app.toast.as_ref().is_some_and(|(_, t)| *t == at) {
                app.toast = None;
                ctx.redraw();
            }
        });
    }

    /// Calls the service and handles the answer on the UI thread.
    fn call(&self, ctx: &Ctx<Self>, request: serde_json::Value, then: impl FnOnce(&mut Cadence, &mut Ctx<Cadence>, service::Reply) + Send + 'static) {
        let sender = ctx.sender();
        self.service.request(request, move |reply| {
            let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                then(app, ctx, reply);
                ctx.redraw();
            }));
        });
    }

    /// Asks the service to look songs up ahead of a click. It skips any it
    /// already has, and runs the newest asks first.
    fn prefetch(&mut self, ids: Vec<String>) {
        let ids: Vec<String> =
            ids.into_iter().filter(|id| !self.downloaded.contains(id) && cached_audio(id).is_none()).collect();
        if !ids.is_empty() {
            self.service.tell(json!({"op": "prefetch", "videos": ids}));
        }
    }

    // -------------------------------------------------------- navigation

    fn go(&mut self, page: Page, ctx: &mut Ctx<Self>) {
        self.menu = None;
        self.renaming = None;
        if *self.page() == page {
            self.stack.last_mut().unwrap().scroll = 0.0;
            return;
        }
        if let Page::Remote(kind, id) = &page {
            self.load_remote(kind.clone(), id.clone(), ctx);
        }
        if page == Page::Search {
            self.search.focused = true;
        }
        // Sidebar destinations start a fresh trail, like Spotify's.
        self.stack.push(View { page, scroll: 0.0 });
        if self.stack.len() > 50 {
            self.stack.remove(0);
        }
        // Get the top of the page ready to play (a remote page that's still
        // loading does this when it arrives).
        let ids: Vec<String> = self.tracks(List::Page).iter().take(PREFETCH_PAGE).map(|t| t.id.clone()).collect();
        self.prefetch(ids);
    }

    fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
            self.menu = None;
            self.renaming = None;
        }
    }

    fn open_card(&mut self, card: Card, ctx: &mut Ctx<Self>) {
        if card.id.is_empty() {
            return;
        }
        self.lib.visited(&card);
        self.save();
        self.go(Page::Remote(card.kind.clone(), card.id.clone()), ctx);
    }

    fn load_remote(&mut self, kind: String, id: String, ctx: &mut Ctx<Self>) {
        let key = (kind.clone(), id.clone());
        if matches!(self.remote.get(&key), Some(Remote::Ready(_) | Remote::Loading)) {
            return;
        }
        // Show the copy from last time at once, and refresh it quietly.
        let saved = std::fs::read_to_string(page_cache(&kind, &id)).ok().and_then(|s| serde_json::from_str::<Collection>(&s).ok());
        let from_disk = saved.is_some();
        if let Some(c) = saved {
            let urls: Vec<String> = c.tracks.iter().take(12).rev().map(|t| t.art.clone()).chain([c.art.clone()]).collect();
            self.queue_art(urls);
            self.remote.insert(key.clone(), Remote::Ready(Box::new(c)));
        } else {
            self.remote.insert(key.clone(), Remote::Loading);
        }
        let op = match kind.as_str() {
            "album" => "album",
            "artist" => "artist",
            _ => "playlist",
        };
        // Playlists come in two steps: the first 100 songs show at once,
        // the rest arrive a moment later.
        let mut request = json!({"op": op, "browse": id});
        if op == "playlist" && !from_disk {
            request["limit"] = 100.into();
        }
        self.call(ctx, request, move |app, ctx, reply| {
            if from_disk {
                // Keep the saved copy unless the fresh one arrived intact.
                if let Ok(Ok(c)) = reply.map(serde_json::from_value::<Collection>) {
                    save_page(&c);
                    if let Some(Remote::Ready(old)) = app.remote.get_mut(&key) {
                        **old = c;
                        ctx.redraw();
                    }
                }
                return;
            }
            let value = match reply {
                Ok(data) => match serde_json::from_value::<Collection>(data) {
                    Ok(c) => Remote::Ready(Box::new(c)),
                    Err(e) => Remote::Failed(format!("Unexpected answer: {e}")),
                },
                Err(e) => Remote::Failed(e),
            };
            if let Remote::Ready(c) = &value {
                if !c.more {
                    save_page(c);
                }
                // The page on screen gets its first songs ready; a page only
                // preloaded under the pointer just its top two.
                let shown = *app.page() == Page::Remote(key.0.clone(), key.1.clone());
                let ids = c.tracks.iter().take(if shown { PREFETCH_PAGE } else { 2 }).map(|t| t.id.clone()).collect();
                app.prefetch(ids);
                // Covers for the top of the page, so they're there on arrival.
                let urls: Vec<String> = c.tracks.iter().take(12).rev().map(|t| t.art.clone()).chain([c.art.clone()]).collect();
                app.queue_art(urls);
                if c.more {
                    app.load_rest(key.clone(), ctx);
                }
            }
            app.remote.insert(key, value);
        });
        self.tick(ctx);
    }

    fn load_rest(&self, key: (String, String), ctx: &Ctx<Self>) {
        self.call(ctx, json!({"op": "playlist", "browse": key.1, "limit": 300}), move |app, ctx, reply| {
            let Ok(Ok(full)) = reply.map(serde_json::from_value::<Collection>) else { return };
            save_page(&full);
            if let Some(Remote::Ready(c)) = app.remote.get_mut(&key) {
                c.tracks = full.tracks;
                c.subtitle = full.subtitle;
                c.more = false;
                ctx.redraw();
            }
        });
    }

    /// Starts loading covers that aren't on screen yet. Later URLs load first.
    fn queue_art(&self, urls: Vec<String>) {
        let mut art = self.art.borrow_mut();
        for url in urls {
            if !url.is_empty() && !art.contains_key(&url) {
                art.insert(url.clone(), Art::Loading);
                self.art_queue.push(url);
            }
        }
    }

    /// Opens what's under the pointer in the background, so the click finds it loaded.
    fn preload(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        let target = match hit {
            Hit::Card(cards, i) => self.cards(cards).get(i).map(|c| (c.kind.clone(), c.id.clone())),
            Hit::TopResult => match self.top_result() {
                Some(Top::Artist(card)) => Some((card.kind, card.id)),
                _ => None,
            },
            Hit::RowArtist(list, i) => self.tracks(list).get(i).map(|t| ("artist".to_string(), t.artist_id.clone())),
            Hit::RowAlbum(list, i) => self.tracks(list).get(i).map(|t| ("album".to_string(), t.album_id.clone())),
            _ => None,
        };
        if let Some((kind, id)) = target.filter(|(_, id)| !id.is_empty()) {
            self.load_remote(kind, id, ctx);
        }
    }

    fn load_home(&mut self, ctx: &mut Ctx<Self>) {
        if self.home_loading || !matches!(self.setup, Setup::Ready) {
            return;
        }
        self.home_loading = true;
        self.call(ctx, json!({"op": "home", "limit": 10}), |app, _ctx, reply| {
            app.home_loading = false;
            match reply.and_then(|v| serde_json::from_value::<Vec<Section>>(v).map_err(|e| e.to_string())) {
                Ok(sections) => {
                    let _ = std::fs::create_dir_all(library::cache_dir());
                    let _ = std::fs::write(home_cache(), serde_json::to_string(&sections).unwrap_or_default());
                    let ids: Vec<String> = sections.iter().flat_map(|s| s.songs.iter().take(2)).take(4)
                        .chain(app.lib.recent.iter().take(4)).map(|t| t.id.clone()).collect();
                    app.home = Some(Ok(sections));
                    app.prefetch(ids);
                }
                // Keep showing the cached feed if there is one.
                Err(e) if !matches!(app.home, Some(Ok(_))) => app.home = Some(Err(e)),
                Err(_) => {}
            }
        });
    }

    // ------------------------------------------------------------ search

    fn edited(&mut self, ctx: &mut Ctx<Self>) {
        self.search.typed += 1;
        let typed = self.search.typed;
        ctx.after(Duration::from_millis(280), move |app: &mut Cadence, ctx| {
            if app.search.typed == typed {
                app.run_search(false, ctx);
            }
        });
    }

    fn run_search(&mut self, remember: bool, ctx: &mut Ctx<Self>) {
        let query = self.search.field.text.trim().to_string();
        if remember {
            self.lib.searched(&query);
            self.save();
        }
        if query.is_empty() {
            self.search.query.clear();
            self.search.status = Status::Idle;
            return;
        }
        let scope = self.search.scope;
        if query == self.search.query && self.search.status == Status::Done && self.search.cache.contains_key(&(query.clone(), scope)) {
            return;
        }
        self.search.query = query.clone();
        if let Some(results) = self.search.cache.get(&(query.clone(), scope)) {
            self.search.results = results.clone();
            self.search.status = Status::Done;
            self.stack.last_mut().unwrap().scroll = 0.0;
            return;
        }
        self.search.sent += 1;
        let sent = self.search.sent;
        self.search.status = Status::Loading;
        self.call(ctx, json!({"op": "search", "q": query, "scope": SCOPES[scope].1}), move |app, _ctx, reply| {
            if app.search.sent != sent {
                return;
            }
            match reply.and_then(|v| serde_json::from_value::<Results>(v).map_err(|e| e.to_string())) {
                Ok(results) => {
                    let ids = results.songs.iter().take(PREFETCH_PAGE).map(|t| t.id.clone()).collect();
                    app.search.cache.insert((query, scope), results.clone());
                    app.search.results = results;
                    app.search.status = Status::Done;
                    if let Some(view) = app.stack.last_mut().filter(|v| v.page == Page::Search) {
                        view.scroll = 0.0;
                    }
                    app.prefetch(ids);
                }
                Err(e) => app.search.status = Status::Failed(e),
            }
        });
        self.tick(ctx);
    }

    // ----------------------------------------------------------- playback

    fn play_list(&mut self, list: List, index: usize, ctx: &mut Ctx<Self>) {
        if list == List::Queue {
            if index < self.queue.len() {
                self.pos = index;
                self.start(ctx);
            }
            return;
        }
        let tracks = self.tracks(list).to_vec();
        self.play_tracks(tracks, index, false, ctx);
    }

    fn play_tracks(&mut self, tracks: Vec<Track>, index: usize, shuffle: bool, ctx: &mut Ctx<Self>) {
        if tracks.is_empty() {
            return;
        }
        let index = index.min(tracks.len() - 1);
        if shuffle {
            self.shuffle = true;
        }
        self.radio_seed.clear();
        if self.shuffle {
            let mut rest = tracks.clone();
            let first = if shuffle { rest.remove(fastrand::usize(..rest.len())) } else { rest.remove(index) };
            fastrand::shuffle(&mut rest);
            rest.insert(0, first);
            self.unshuffled = Some(tracks);
            self.queue = rest;
            self.pos = 0;
        } else {
            self.unshuffled = None;
            self.queue = tracks;
            self.pos = index;
        }
        self.start(ctx);
    }

    fn halt(&mut self) {
        self.generation += 1;
        self.playback = None;
        self.clock = None;
    }

    /// Starts the current song from the beginning.
    fn start(&mut self, ctx: &mut Ctx<Self>) {
        let Some(track) = self.current().cloned() else { return };
        self.halt();
        self.base = 0.0;
        self.duration = track.duration as f64;
        self.retried = false;
        self.source = None;
        self.playing = true;
        ctx.set_title(format!("{} · {}", track.title, track.artists));
        self.lib.played(&track);
        self.save();
        // Only the song played is saved whole; the helper saves the next
        // ones' first seconds along with their prefetch.
        self.cache_now(vec![track.id.clone()]);
        self.resolve(track, false, ctx);
        // Get the next songs' streams ready, and keep the music going.
        let next: Vec<String> = self.queue.iter().skip(self.pos + 1).take(3).map(|t| t.id.clone()).collect();
        self.prefetch(next);
        self.extend_with_radio(ctx);
    }

    /// Finds the audio for `track` (a download, or the YouTube stream) and plays it.
    fn resolve(&mut self, track: Track, fresh: bool, ctx: &mut Ctx<Self>) {
        if let Some(path) = self.lib.local_file(&track.id).or_else(|| if fresh { None } else { cached_audio(&track.id) }) {
            self.source = Some((track.id.clone(), audio::Source::File(path)));
            self.resume(ctx);
            return;
        }
        // Play the song's saved first seconds while its stream is looked up.
        if !fresh && self.base < audio::INTRO - 0.5 && let Some(path) = intro_audio(&track.id) {
            let rest = Arc::new(std::sync::Mutex::new(None));
            self.source = Some((track.id.clone(), audio::Source::Intro { path, rest }));
            if self.playing {
                self.resume(ctx);
            }
        }
        self.loading = true;
        let generation = self.generation;
        let asked = track.id.clone();
        self.call(ctx, json!({"op": "stream", "video": track.id, "fresh": fresh}), move |app, ctx, reply| {
            if app.generation != generation {
                return;
            }
            match reply {
                Ok(data) => {
                    let url = data["url"].as_str().unwrap_or_default().to_string();
                    let user_agent = data["headers"]["User-Agent"].as_str().map(String::from);
                    let mut track = track;
                    // A music video was swapped for its official song: show and remember that.
                    if let Some(song) = data.get("song").and_then(|s| serde_json::from_value::<Track>(s.clone()).ok())
                        && !song.title.is_empty()
                        && app.current().is_some_and(|t| t.id == track.id)
                    {
                        app.lib.recent.retain(|t| t.id != track.id);
                        app.lib.played(&song);
                        app.save();
                        app.queue[app.pos] = song.clone();
                        app.duration = song.duration as f64;
                        ctx.set_title(format!("{} · {}", song.title, song.artists));
                        track = song;
                    }
                    if app.duration <= 0.0 {
                        app.duration = data["duration"].as_f64().unwrap_or(0.0);
                    }
                    let stream = audio::Source::Url { url, user_agent };
                    // The intro playing hands over to the stream by itself.
                    let mut handed = false;
                    if let Some((id, audio::Source::Intro { rest, .. })) = &app.source
                        && *id == asked
                    {
                        *rest.lock().unwrap() = Some(stream.clone());
                        handed = app.playback.is_some();
                    }
                    app.source = Some((track.id.clone(), stream));
                    if handed {
                    } else if app.playing {
                        app.resume(ctx);
                    } else {
                        app.loading = false;
                    }
                }
                Err(e) => app.failed(e, ctx),
            }
        });
        self.tick(ctx);
    }

    /// Plays the resolved source from `base`.
    fn resume(&mut self, ctx: &mut Ctx<Self>) {
        let Some((id, _)) = &self.source else { return };
        if self.current().is_none_or(|t| t.id != *id) {
            return;
        }
        self.halt();
        self.loading = true;
        let Some((_, source)) = &self.source else { return };
        let generation = self.generation;
        let sender = ctx.sender();
        let result = audio::play(source, self.base, self.volume.clone(), move |event| {
            let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                if app.generation == generation {
                    app.audio_event(event, ctx);
                }
            }));
        });
        match result {
            Ok(playback) => self.playback = Some(playback),
            Err(e) => self.failed(e, ctx),
        }
        self.tick(ctx);
    }

    fn audio_event(&mut self, event: audio::Event, ctx: &mut Ctx<Self>) {
        match event {
            audio::Event::Started => {
                self.loading = false;
                self.clock = Some(Instant::now());
            }
            audio::Event::Waiting => {
                // The intro ran out before the stream came: hold the clock.
                self.base = self.position();
                self.clock = None;
                self.loading = true;
            }
            audio::Event::Ended { heard: true } => self.finished(ctx),
            audio::Event::Ended { heard: false } => {
                // A stream URL can stop working; look it up again once.
                let streamed = matches!(self.source, Some((_, audio::Source::Url { .. })));
                if streamed && !self.retried && let Some(track) = self.current().cloned() {
                    self.retried = true;
                    // Carry on from where an intro left off.
                    self.base = self.position();
                    self.resolve(track, true, ctx);
                } else {
                    self.failed("This song couldn't be played".into(), ctx);
                }
            }
        }
        ctx.redraw();
    }

    fn failed(&mut self, error: String, ctx: &mut Ctx<Self>) {
        self.loading = false;
        let hint = if error.contains("Sign in") || error.contains("bot") {
            "YouTube wants a sign-in: turn on browser cookies in Settings".to_string()
        } else {
            error
        };
        self.toast(hint, ctx);
        // Like Spotify, skip what can't be played, unless it's the last song.
        if self.pos + 1 < self.queue.len() {
            self.pos += 1;
            let generation = self.generation;
            ctx.after(Duration::from_millis(900), move |app: &mut Cadence, ctx| {
                if app.generation == generation {
                    app.start(ctx);
                }
            });
        } else {
            self.halt();
            self.playing = false;
        }
    }

    fn finished(&mut self, ctx: &mut Ctx<Self>) {
        if self.repeat == Repeat::One {
            self.base = 0.0;
            self.resume(ctx);
        } else if self.pos + 1 < self.queue.len() {
            self.pos += 1;
            self.start(ctx);
        } else if self.repeat == Repeat::All && !self.queue.is_empty() {
            self.pos = 0;
            self.start(ctx);
        } else {
            self.halt();
            self.playing = false;
            self.base = 0.0;
        }
    }

    /// Autoplay: when the queue is about to run out, add songs like the last one.
    fn extend_with_radio(&mut self, ctx: &mut Ctx<Self>) {
        if !self.lib.settings.autoplay || self.repeat != Repeat::Off || self.pos + 2 < self.queue.len() {
            return;
        }
        let Some(last) = self.queue.last().map(|t| t.id.clone()) else { return };
        if self.radio_seed == last {
            return;
        }
        self.radio_seed = last.clone();
        self.call(ctx, json!({"op": "radio", "video": last}), move |app, _ctx, reply| {
            let Ok(data) = reply else { return };
            let Ok(tracks) = serde_json::from_value::<Vec<Track>>(data) else { return };
            if app.queue.last().is_none_or(|t| t.id != last) {
                return;
            }
            let known: HashSet<String> = app.queue.iter().map(|t| t.id.clone()).collect();
            app.queue.extend(tracks.into_iter().filter(|t| !known.contains(&t.id)));
            let next: Vec<String> = app.queue.iter().skip(app.pos + 1).take(2).map(|t| t.id.clone()).collect();
            app.prefetch(next);
        });
    }

    fn toggle(&mut self, ctx: &mut Ctx<Self>) {
        if self.current().is_none() {
            let liked = self.lib.liked.clone();
            if !liked.is_empty() {
                self.play_tracks(liked, 0, false, ctx);
            }
            return;
        }
        if self.playing {
            self.base = self.position();
            self.halt();
            self.playing = false;
            self.loading = false;
        } else {
            self.playing = true;
            if self.source.as_ref().is_some_and(|(id, _)| self.current().is_some_and(|t| t.id == *id)) {
                self.resume(ctx);
            } else if let Some(track) = self.current().cloned() {
                self.resolve(track, false, ctx);
            }
        }
    }

    fn seek(&mut self, t: f64, ctx: &mut Ctx<Self>) {
        if self.current().is_none() {
            return;
        }
        self.base = if self.duration > 0.0 { t.clamp(0.0, self.duration - 0.5) } else { t.max(0.0) };
        if self.playing {
            if self.source.is_some() {
                self.resume(ctx);
            }
        } else {
            self.clock = None;
        }
    }

    fn step(&mut self, delta: i32, ctx: &mut Ctx<Self>) {
        if delta < 0 && self.position() > 3.0 {
            self.seek(0.0, ctx);
            return;
        }
        let next = self.pos as i64 + delta as i64;
        if next >= 0 && (next as usize) < self.queue.len() {
            self.pos = next as usize;
            self.start(ctx);
        } else if delta > 0 && self.repeat == Repeat::All && !self.queue.is_empty() {
            self.pos = 0;
            self.start(ctx);
        }
    }

    fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        let Some(current) = self.current().cloned() else {
            self.unshuffled = None;
            return;
        };
        if self.shuffle {
            let original = self.queue.clone();
            let mut rest: Vec<Track> = self.queue.drain(self.pos + 1..).collect();
            fastrand::shuffle(&mut rest);
            self.queue.extend(rest);
            self.unshuffled = Some(original);
        } else if let Some(original) = self.unshuffled.take() {
            self.pos = original.iter().position(|t| t.id == current.id).unwrap_or(0);
            self.queue = original;
        }
    }

    fn set_volume(&mut self, v: f32) {
        self.lib.settings.volume = v.clamp(0.0, 1.0);
        self.muted = false;
        self.volume.store((self.level() * 1000.0) as u32, Ordering::Relaxed);
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.volume.store(if self.muted { 0 } else { (self.level() * 1000.0) as u32 }, Ordering::Relaxed);
    }

    fn like(&mut self, track: &Track, ctx: &mut Ctx<Self>) {
        let liked = self.lib.toggle_like(track);
        self.save();
        self.toast(if liked { "Added to Liked Songs" } else { "Removed from Liked Songs" }, ctx);
    }

    // ---------------------------------------------------------- downloads

    fn download(&mut self, track: Track, ctx: &mut Ctx<Self>) {
        if self.downloaded.contains(&track.id) || self.downloads.contains_key(&track.id) {
            return;
        }
        self.downloads.insert(track.id.clone(), 0.0);
        let id = track.id.clone();
        let sender = ctx.sender();
        let progress_id = id.clone();
        let progress = move |fraction: f32| {
            let id = progress_id.clone();
            let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                if let Some(p) = app.downloads.get_mut(&id) {
                    *p = fraction;
                    ctx.redraw();
                }
            }));
        };
        let sender = ctx.sender();
        let request = json!({
            "op": "download", "track": track, "folder": self.lib.settings.folder, "format": self.lib.settings.format,
        });
        self.service.request_with_progress(request, Some(progress), move |reply| {
            let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                app.downloads.remove(&id);
                match reply {
                    Ok(data) => {
                        let path = PathBuf::from(data["path"].as_str().unwrap_or_default());
                        app.lib.downloads.retain(|d| d.track.id != track.id);
                        app.lib.downloads.insert(0, Download { track: track.clone(), path });
                        app.refresh_offline();
                        app.save();
                        if app.downloads.is_empty() {
                            app.toast(format!("Downloaded {}", track.title), ctx);
                        }
                    }
                    Err(e) => app.toast(format!("Couldn't download {}: {e}", track.title), ctx),
                }
                ctx.redraw();
            }));
        });
        self.tick(ctx);
    }

    fn download_all(&mut self, tracks: Vec<Track>, ctx: &mut Ctx<Self>) {
        let n = tracks.iter().filter(|t| !self.downloaded.contains(&t.id)).count();
        for track in tracks {
            self.download(track, ctx);
        }
        if n > 0 {
            self.toast(format!("Downloading {}", songs(n)), ctx);
        }
    }

    // ------------------------------------------------------------- ticks

    /// Redraws while something moves: the clock while playing, spinners while loading.
    fn tick(&mut self, ctx: &mut Ctx<Self>) {
        if self.ticking {
            return;
        }
        let busy = self.busy();
        if !busy && !self.playing {
            return;
        }
        self.ticking = true;
        let delay = if busy || (self.playing && self.bars_visible.get()) { 33 } else { 250 };
        ctx.after(Duration::from_millis(delay), |app: &mut Cadence, ctx| {
            app.ticking = false;
            app.phase = (app.phase + 0.033) % 1.0;
            ctx.redraw();
            app.tick(ctx);
        });
    }

    fn busy(&self) -> bool {
        self.loading
            || self.search.status == Status::Loading
            || matches!(self.setup, Setup::Installing)
            || self.remote.values().any(|r| matches!(r, Remote::Loading))
            || (self.home.is_none() && self.home_loading)
            || !self.downloads.is_empty()
    }

    fn start_art_workers(&mut self, ctx: &Ctx<Self>) {
        for _ in 0..10 {
            let queue = self.art_queue.clone();
            let service = self.service.clone();
            let sender = ctx.sender();
            std::thread::spawn(move || {
                loop {
                    let url = queue.pop();
                    let pixmap = service::fetch_art(&service, &url).and_then(|mut rgba| {
                        // ffmpeg gives straight alpha; tiny-skia wants premultiplied.
                        for px in rgba.chunks_exact_mut(4) {
                            if px[3] < 255 {
                                let a = px[3] as u16;
                                for c in &mut px[..3] {
                                    *c = (*c as u16 * a / 255) as u8;
                                }
                            }
                        }
                        Pixmap::from_vec(rgba, IntSize::from_wh(service::ART_PX, service::ART_PX)?)
                    });
                    let sent = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                        app.art.borrow_mut().insert(url, pixmap.map_or(Art::Missing, Art::Ready));
                        ctx.redraw();
                    }));
                    if sent.is_err() {
                        return;
                    }
                }
            });
        }
    }

    // ------------------------------------------------------------ actions

    fn open_menu(&mut self, list: List, index: usize, x: f32, y: f32) {
        let Some(track) = self.tracks(list).get(index).cloned() else { return };
        let mut items: Vec<(String, Action)> = vec![
            ("Play next".into(), Action::PlayNext),
            ("Add to queue".into(), Action::AddToQueue),
            ("Go to song radio".into(), Action::Radio),
            (if self.lib.is_liked(&track.id) { "Remove from Liked Songs" } else { "Save to Liked Songs" }.into(), Action::Like),
        ];
        if !self.downloaded.contains(&track.id) {
            items.push(("Download".into(), Action::Download));
        }
        if !track.artist_id.is_empty() {
            items.push(("Go to artist".into(), Action::Artist));
        }
        if !track.album_id.is_empty() {
            items.push(("Go to album".into(), Action::Album));
        }
        if list == List::Page
            && let Page::Playlist(p) = *self.page()
        {
            items.push(("Remove from this playlist".into(), Action::RemoveFromPlaylist(p, index)));
        }
        if list == List::Queue && index != self.pos {
            items.push(("Remove from queue".into(), Action::RemoveFromQueue(index)));
        }
        items.push(("Add to playlist".into(), Action::Header));
        for (i, playlist) in self.lib.playlists.iter().enumerate().take(8) {
            items.push((playlist.name.clone(), Action::AddTo(i)));
        }
        items.push(("New playlist".into(), Action::NewPlaylistWith));
        self.menu = Some(Menu { x, y, track, items });
    }

    fn menu_action(&mut self, index: usize, ctx: &mut Ctx<Self>) {
        let Some(menu) = self.menu.take() else { return };
        let Some((_, action)) = menu.items.get(index).cloned() else { return };
        let track = menu.track;
        match action {
            Action::Header => {
                self.menu = Some(Menu { items: menu.items, track, ..menu });
            }
            Action::PlayNext | Action::AddToQueue => {
                if self.queue.is_empty() {
                    self.play_tracks(vec![track], 0, false, ctx);
                    return;
                }
                let at = if matches!(action, Action::PlayNext) { self.pos + 1 } else { self.queue.len() };
                self.queue.insert(at, track);
                self.toast("Added to queue", ctx);
            }
            Action::Radio => self.start_radio(track, ctx),
            Action::Like => self.like(&track, ctx),
            Action::Download => self.download(track, ctx),
            Action::Artist => self.go(Page::Remote("artist".into(), track.artist_id.clone()), ctx),
            Action::Album => self.go(Page::Remote("album".into(), track.album_id.clone()), ctx),
            Action::AddTo(p) => {
                let added = self.lib.add_to_playlist(p, &track);
                self.save();
                let name = self.lib.playlists[p].name.clone();
                self.toast(if added { format!("Added to {name}") } else { format!("Already in {name}") }, ctx);
            }
            Action::NewPlaylistWith => {
                let p = self.lib.new_playlist();
                self.lib.add_to_playlist(p, &track);
                self.save();
                self.go(Page::Playlist(p), ctx);
            }
            Action::RemoveFromPlaylist(p, i) => {
                if let Some(list) = self.lib.playlists.get_mut(p)
                    && i < list.tracks.len()
                {
                    list.tracks.remove(i);
                    self.save();
                }
            }
            Action::RemoveFromQueue(i) => {
                if i < self.queue.len() && i != self.pos {
                    self.queue.remove(i);
                    if i < self.pos {
                        self.pos -= 1;
                    }
                }
            }
        }
    }

    /// Plays a song followed by an endless mix of similar songs.
    fn start_radio(&mut self, seed: Track, ctx: &mut Ctx<Self>) {
        self.toast(format!("Starting radio from {}", seed.title), ctx);
        self.call(ctx, json!({"op": "radio", "video": seed.id}), move |app, ctx, reply| {
            match reply.and_then(|v| serde_json::from_value::<Vec<Track>>(v).map_err(|e| e.to_string())) {
                Ok(mut tracks) => {
                    if tracks.first().is_none_or(|t| t.id != seed.id) {
                        tracks.insert(0, seed);
                    }
                    app.shuffle = false;
                    app.play_tracks(tracks, 0, false, ctx);
                }
                Err(e) => app.toast(e, ctx),
            }
        });
    }

    fn delete_playlist(&mut self, index: usize) {
        if index >= self.lib.playlists.len() {
            return;
        }
        self.lib.playlists.remove(index);
        self.save();
        self.stack.retain(|v| v.page != Page::Playlist(index));
        for view in &mut self.stack {
            if let Page::Playlist(i) = &mut view.page
                && *i > index
            {
                *i -= 1;
            }
        }
        if self.stack.is_empty() {
            self.stack.push(View { page: Page::Home, scroll: 0.0 });
        }
    }

    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        if !matches!(hit, Hit::Field) {
            self.search.focused = false;
        }
        if !matches!(hit, Hit::Rename) && self.renaming.is_some() {
            self.commit_rename();
        }
        match hit {
            Hit::Blank => {}
            Hit::Dismiss => self.menu = None,
            Hit::Home => {
                self.go(Page::Home, ctx);
                self.load_home(ctx);
            }
            Hit::SearchNav => self.go(Page::Search, ctx),
            Hit::Liked => self.go(Page::Liked, ctx),
            Hit::Downloads => self.go(Page::Downloads, ctx),
            Hit::Settings => self.go(Page::Settings, ctx),
            Hit::Playlist(i) => self.go(Page::Playlist(i), ctx),
            Hit::QueueBtn => {
                if *self.page() == Page::Queue {
                    self.back();
                } else {
                    self.go(Page::Queue, ctx);
                }
            }
            Hit::NewPlaylist => {
                let p = self.lib.new_playlist();
                self.save();
                self.go(Page::Playlist(p), ctx);
                self.renaming = Some(Editor::new(self.lib.playlists[p].name.clone()));
            }
            Hit::Back => self.back(),
            Hit::Field => self.search.focused = true,
            Hit::ClearField => {
                self.search.field = Editor::new(String::new());
                self.search.focused = true;
                self.run_search(false, ctx);
            }
            Hit::Scope(i) => {
                self.search.scope = i;
                self.stack.last_mut().unwrap().scroll = 0.0;
                self.run_search(false, ctx);
            }
            Hit::RecentSearch(i) => {
                if let Some(query) = self.lib.searches.get(i).cloned() {
                    self.search.field = Editor::at_end(query);
                    self.run_search(true, ctx);
                }
            }
            Hit::Row(list, i) | Hit::SongCard(list, i) => {
                if self.search.status == Status::Done && list == List::Search {
                    let query = self.search.query.clone();
                    self.lib.searched(&query);
                }
                let same = self.current().is_some_and(|t| self.tracks(list).get(i).is_some_and(|x| x.id == t.id));
                if same && list != List::Queue {
                    self.toggle(ctx);
                } else {
                    self.play_list(list, i, ctx);
                }
            }
            Hit::RowLike(list, i) => {
                if let Some(track) = self.tracks(list).get(i).cloned() {
                    self.like(&track, ctx);
                }
            }
            Hit::RowMore(list, i) => {
                let (x, y) = self.mouse;
                self.open_menu(list, i, x - 200.0, y);
            }
            Hit::RowArtist(list, i) => {
                if let Some(id) = self.tracks(list).get(i).map(|t| t.artist_id.clone()).filter(|s| !s.is_empty()) {
                    self.go(Page::Remote("artist".into(), id), ctx);
                }
            }
            Hit::RowAlbum(list, i) => {
                if let Some(id) = self.tracks(list).get(i).map(|t| t.album_id.clone()).filter(|s| !s.is_empty()) {
                    self.go(Page::Remote("album".into(), id), ctx);
                }
            }
            Hit::Card(cards, i) => {
                if let Some(card) = self.cards(cards).get(i).cloned() {
                    self.open_card(card, ctx);
                }
            }
            Hit::TopResult => match self.top_result() {
                Some(Top::Artist(card)) => self.open_card(card, ctx),
                Some(Top::Song(i)) => self.play_list(List::Search, i, ctx),
                None => {}
            },
            Hit::PlayAll | Hit::ShuffleAll => {
                let tracks = self.page_tracks();
                let playing_this = !tracks.is_empty()
                    && self.unshuffled.as_ref().unwrap_or(&self.queue).iter().map(|t| &t.id).eq(tracks.iter().map(|t| &t.id));
                if hit == Hit::PlayAll && playing_this {
                    self.toggle(ctx);
                } else if hit == Hit::ShuffleAll {
                    self.play_tracks(tracks, 0, true, ctx);
                } else {
                    self.shuffle = false;
                    self.play_tracks(tracks, 0, false, ctx);
                }
            }
            Hit::DownloadAll => {
                let tracks = self.page_tracks();
                self.download_all(tracks, ctx);
            }
            Hit::Save => {
                if let Some(c) = self.collection(self.page()).cloned() {
                    let exists = self.lib.playlists.iter().position(|p| p.name == c.title);
                    let p = exists.unwrap_or_else(|| {
                        let p = self.lib.new_playlist();
                        self.lib.playlists[p].name = c.title.clone();
                        p
                    });
                    for t in &c.tracks {
                        self.lib.add_to_playlist(p, t);
                    }
                    self.save();
                    self.toast(format!("Saved to Your Library as “{}”", c.title), ctx);
                }
            }
            Hit::Rename => {
                if let Page::Playlist(p) = *self.page()
                    && self.renaming.is_none()
                {
                    self.renaming = Some(Editor::new(self.lib.playlists[p].name.clone()));
                    self.renaming.as_mut().unwrap().key(Keysym::a, true, false);
                }
            }
            Hit::Delete => {
                if let Page::Playlist(p) = *self.page() {
                    let name = self.lib.playlists[p].name.clone();
                    self.delete_playlist(p);
                    self.toast(format!("Deleted {name}"), ctx);
                }
            }
            Hit::HeaderArtist => {
                if let Some(id) = self.collection(self.page()).map(|c| c.artist_id.clone()).filter(|s| !s.is_empty()) {
                    self.go(Page::Remote("artist".into(), id), ctx);
                }
            }
            Hit::OpenFolder => open_folder(&self.lib.settings.folder),
            Hit::Radio => {
                if let Some(first) = self.page_tracks().first().cloned() {
                    self.start_radio(first, ctx);
                }
            }
            Hit::PlayPause => self.toggle(ctx),
            Hit::Next => self.step(1, ctx),
            Hit::Prev => self.step(-1, ctx),
            Hit::Shuffle => self.toggle_shuffle(),
            Hit::Repeat => {
                self.repeat = match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
            }
            Hit::Seek => {
                if self.duration > 0.0 {
                    let (x, w) = self.seek_track.get();
                    self.scrubbing = Some(((self.mouse.0 - x) / w).clamp(0.0, 1.0) as f64 * self.duration);
                }
            }
            Hit::Volume => {
                self.dragging_volume = true;
                let (x, w) = self.volume_track.get();
                self.set_volume((self.mouse.0 - x) / w);
            }
            Hit::Mute => self.toggle_mute(),
            Hit::LikeNow => {
                if let Some(track) = self.current().cloned() {
                    self.like(&track, ctx);
                }
            }
            Hit::DownloadNow => {
                if let Some(track) = self.current().cloned() {
                    self.download(track, ctx);
                }
            }
            Hit::NowTitle => {
                if let Some(id) = self.current().map(|t| t.album_id.clone()).filter(|s| !s.is_empty()) {
                    self.go(Page::Remote("album".into(), id), ctx);
                }
            }
            Hit::NowArtist => {
                if let Some(id) = self.current().map(|t| t.artist_id.clone()).filter(|s| !s.is_empty()) {
                    self.go(Page::Remote("artist".into(), id), ctx);
                }
            }
            Hit::MenuItem(i) => self.menu_action(i, ctx),
            Hit::Scrollbar => {
                if let Some((thumb_y, thumb_h, view, max)) = self.thumb.get() {
                    let y = self.mouse.1;
                    // Clicking the track jumps there; then the thumb follows the pointer.
                    if y < thumb_y || y > thumb_y + thumb_h {
                        let (_, top, _, _) = self.content.get();
                        let fraction = ((y - top - thumb_h / 2.0) / (view - thumb_h)).clamp(0.0, 1.0);
                        self.stack.last_mut().unwrap().scroll = fraction * max;
                    }
                    self.dragging_thumb = Some((y, self.view().scroll));
                }
            }
            Hit::Install => {
                self.setup = Setup::Installing;
                let sender = ctx.sender();
                service::install(move |result| {
                    let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                        app.setup = match result {
                            Ok(()) if service::installed() => Setup::Ready,
                            Ok(()) => Setup::Failed("Installed, but the libraries couldn't be found".into()),
                            Err(e) => Setup::Failed(e),
                        };
                        if matches!(app.setup, Setup::Ready) {
                            app.service.warm_up();
                            app.load_home(ctx);
                        }
                        ctx.redraw();
                    }));
                });
                self.tick(ctx);
            }
            Hit::Format(i) => {
                self.lib.settings.format = FORMATS[i].into();
                self.save();
            }
            Hit::Folder => {
                let sender = ctx.sender();
                let current = self.lib.settings.folder.clone();
                std::thread::spawn(move || {
                    if let Some(folder) = pick_folder(&current) {
                        let _ = sender.send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| {
                            app.lib.settings.folder = folder;
                            app.save();
                            ctx.redraw();
                        }));
                    }
                });
            }
            Hit::Cookies => {
                let specs: Vec<Option<String>> =
                    std::iter::once(None).chain(self.browsers.iter().map(|(_, s)| Some(s.clone()))).collect();
                let i = specs.iter().position(|s| *s == self.lib.settings.cookies).unwrap_or(0);
                self.lib.settings.cookies = specs[(i + 1) % specs.len()].clone();
                self.service.set_cookies(self.lib.settings.cookies.clone());
                self.prefetched.clear();
                self.save();
            }
            Hit::Autoplay => {
                self.lib.settings.autoplay = !self.lib.settings.autoplay;
                self.save();
            }
            Hit::RetryHome => {
                self.home = None;
                self.load_home(ctx);
                self.tick(ctx);
            }
        }
    }

    fn commit_rename(&mut self) {
        let Some(editor) = self.renaming.take() else { return };
        let name = editor.text.trim();
        if let Page::Playlist(p) = *self.page()
            && !name.is_empty()
            && let Some(list) = self.lib.playlists.get_mut(p)
        {
            list.name = name.to_string();
            self.save();
        }
    }

    fn page_tracks(&self) -> Vec<Track> {
        self.tracks(List::Page).to_vec()
    }

    fn top_result(&self) -> Option<Top> {
        let query = self.search.query.to_lowercase();
        let r = &self.search.results;
        if let Some(artist) = r.artists.first()
            && (artist.title.to_lowercase() == query || r.songs.is_empty())
        {
            return Some(Top::Artist(artist.clone()));
        }
        if !r.songs.is_empty() {
            return Some(Top::Song(0));
        }
        r.artists.first().cloned().map(Top::Artist)
    }

    fn max_scroll(&self) -> f32 {
        let (_, y, _, bottom) = self.content.get();
        (self.content_h.get() - (bottom - y)).max(0.0)
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.borrow().iter().rev().find(|(hx, hy, hw, hh, _)| x >= *hx && x < hx + hw && y >= *hy && y < hy + hh).map(|h| h.4)
    }
}

enum Top {
    Artist(Card),
    Song(usize),
}

// ------------------------------------------------------------------ drawing

struct Ink {
    p: AppPalette,
    f: Arc<Fonts>,
    accent: Color,
    on_accent: Color,
    /// Hover: a light accent tint. Lumen apps never use grey fills.
    hover: Color,
    /// Selected rows and items: the saturated accent.
    selected: Color,
    /// Thin outlines that mark edges.
    line: Color,
}

/// A white surface marked by a thin grey outline: Lumen's panel style.
fn panel(c: &mut Canvas, ink: &Ink, x: f32, y: f32, w: f32, h: f32, r: f32) {
    c.rounded_rect(x, y, w, h, r, ink.p.surface);
    c.rounded_rect_outline(x, y, w, h, r, 1.0, ink.line);
}

impl Cadence {
    fn push(&self, x: f32, y: f32, w: f32, h: f32, hit: Hit) {
        self.hits.borrow_mut().push((x, y, w, h, hit));
    }

    /// A hit inside the scrolling content, clipped to what's visible.
    fn push_content(&self, x: f32, y: f32, w: f32, h: f32, hit: Hit) {
        let (_, top, _, bottom) = self.content.get();
        let (a, b) = (y.max(top), (y + h).min(bottom));
        if b > a {
            self.push(x, a, w, b - a, hit);
        }
    }

    fn hovered(&self, hit: Hit) -> bool {
        self.hover == Some(hit)
    }

    fn draw_art(&self, c: &mut Canvas, ink: &Ink, url: &str, x: f32, y: f32, size: f32, radius: f32, fallback: Icon) {
        if !url.is_empty() {
            let mut art = self.art.borrow_mut();
            match art.get(url) {
                Some(Art::Ready(pixmap)) => {
                    c.image_cover(pixmap, x, y, size, size, radius);
                    return;
                }
                Some(_) => {}
                None => {
                    art.insert(url.to_string(), Art::Loading);
                    self.art_queue.push(url.to_string());
                }
            }
        }
        panel(c, ink, x, y, size, size, radius);
        if fallback == Icon::Play {
            c.symbol(Symbol::Music, x + size / 2.0, y + size / 2.0, size * 0.4, ink.p.on_surface_variant);
        } else {
            icons::draw(c, fallback, x + size / 2.0, y + size / 2.0, size * 0.4, ink.p.on_surface_variant);
        }
    }

    fn icon_button(&self, c: &mut Canvas, ink: &Ink, icon: Icon, cx: f32, cy: f32, size: f32, hit: Hit, color: Color, content: bool) {
        let r = size * 0.85;
        if self.hovered(hit) {
            c.circle(cx, cy, r, ink.hover);
        }
        icons::draw(c, icon, cx, cy, size, color);
        if content {
            self.push_content(cx - r, cy - r, r * 2.0, r * 2.0, hit);
        } else {
            self.push(cx - r, cy - r, r * 2.0, r * 2.0, hit);
        }
    }

    fn spinner(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, color: Color) {
        let start = self.phase * 360.0;
        let mut b = tiny_skia::PathBuilder::new();
        for i in 0..=20 {
            let a = (start + 270.0 * i as f32 / 20.0).to_radians();
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        if let Some(path) = b.finish() {
            c.stroke_path(&path, 2.5, color);
        }
    }

    fn message(&self, c: &mut Canvas, ink: &Ink, x: f32, w: f32, y: f32, title: &str, detail: &str, error: bool) {
        c.text(&ink.f, title, x + w / 2.0, y, 18.0, Weight::Medium, Align::Center, ink.p.on_surface);
        let detail = Canvas::ellipsize(&ink.f, detail, 13.0, Weight::Regular, w - 48.0);
        c.text(&ink.f, &detail, x + w / 2.0, y + 28.0, 13.0, Weight::Regular, Align::Center, if error { ink.p.error } else { ink.p.on_surface_variant });
    }

    fn section_title(&self, c: &mut Canvas, ink: &Ink, x: f32, y: f32, title: &str) -> f32 {
        c.text(&ink.f, title, x, y + 18.0, 22.0, Weight::Medium, Align::Start, ink.p.on_surface);
        48.0
    }

    // ------------------------------------------------------------- rows

    #[allow(clippy::too_many_arguments)]
    fn draw_tracks(&self, c: &mut Canvas, ink: &Ink, list: List, tracks: &[Track], range: std::ops::Range<usize>, x0: f32, y0: f32, w: f32, show_art: bool) -> f32 {
        let (_, top, _, bottom) = self.content.get();
        let current = self.current().map(|t| t.id.as_str());
        let x1 = x0 + w;
        let album_x = (w > 620.0).then(|| x0 + (w * 0.55).max(360.0));
        let mut y = y0;
        for i in range {
            let Some(t) = tracks.get(i) else { break };
            if y + ROW_H < top || y > bottom {
                y += ROW_H;
                continue;
            }
            let row_hovered = matches!(self.hover, Some(Hit::Row(l, j) | Hit::RowLike(l, j) | Hit::RowMore(l, j) | Hit::RowArtist(l, j) | Hit::RowAlbum(l, j)) if l == list && j == i);
            let is_current = current == Some(t.id.as_str()) && (list != List::Queue || i == self.pos);
            if row_hovered {
                c.rounded_rect(x0, y, w, ROW_H, 6.0, ink.hover);
            }
            self.push_content(x0, y, w, ROW_H, Hit::Row(list, i));
            let cy = y + ROW_H / 2.0;
            // The accent can be a light colour, so the playing song is bold rather than tinted.
            let title_ink = ink.p.on_surface;
            let title_weight = if is_current { Weight::Medium } else { Weight::Regular };

            // Number, or play / now-playing.
            if row_hovered {
                icons::draw(c, if is_current && self.playing { Icon::Pause } else { Icon::Play }, x0 + 22.0, cy, 14.0, ink.p.on_surface);
            } else if is_current && self.playing {
                // Three bars bouncing at different rates, from the clock, ~30 fps.
                self.bars_visible.set(true);
                let t = self.started_at.elapsed().as_secs_f32();
                for (k, speed) in [5.1f32, 7.3, 6.2].iter().enumerate() {
                    let wave = if self.clock.is_some() { (t * speed + k as f32 * 2.1).sin() * 0.5 + 0.5 } else { 0.4 };
                    let hh = 3.0 + 11.0 * wave;
                    c.rounded_rect(x0 + 14.5 + k as f32 * 5.0, cy + 7.0 - hh, 3.0, hh, 1.5, ink.p.primary);
                }
            } else {
                c.text(&ink.f, &(i + 1).to_string(), x0 + 22.0, cy, 13.0, Weight::Regular, Align::Center, ink.p.on_surface_variant);
            }
            let mut tx = x0 + 44.0;
            if show_art {
                self.draw_art(c, ink, &t.art, tx, cy - 20.0, 40.0, 4.0, Icon::Play);
                tx += 52.0;
            }
            // Right-hand columns.
            let more_x = x1 - 20.0;
            let time_x = x1 - 44.0;
            let like_x = x1 - 92.0;
            let dl_x = x1 - 124.0;
            let text_end = album_x.unwrap_or(dl_x - 16.0) - 16.0;
            let title = Canvas::ellipsize(&ink.f, &t.title, 14.0, title_weight, text_end - tx);
            c.text(&ink.f, &title, tx, cy - 9.0, 14.0, title_weight, Align::Start, title_ink);
            let artists = Canvas::ellipsize(&ink.f, &t.artists, 12.0, Weight::Regular, text_end - tx);
            let aw = Canvas::text_width(&ink.f, &artists, 12.0, Weight::Regular);
            let artist_hit = Hit::RowArtist(list, i);
            let artist_ink = if self.hovered(artist_hit) { ink.p.on_surface } else { ink.p.on_surface_variant };
            c.text(&ink.f, &artists, tx, cy + 10.0, 12.0, Weight::Regular, Align::Start, artist_ink);
            if self.hovered(artist_hit) {
                c.line(tx, cy + 18.0, tx + aw, cy + 18.0, 1.0, artist_ink);
            }
            if !t.artist_id.is_empty() {
                self.push_content(tx, cy + 2.0, aw, 16.0, artist_hit);
            }
            if let Some(ax) = album_x
                && !t.album.is_empty()
            {
                let album = Canvas::ellipsize(&ink.f, &t.album, 13.0, Weight::Regular, dl_x - 24.0 - ax);
                let hit = Hit::RowAlbum(list, i);
                let color = if self.hovered(hit) { ink.p.on_surface } else { ink.p.on_surface_variant };
                let width = c.text(&ink.f, &album, ax, cy, 13.0, Weight::Regular, Align::Start, color);
                if self.hovered(hit) {
                    c.line(ax, cy + 9.0, ax + width, cy + 9.0, 1.0, color);
                }
                if !t.album_id.is_empty() {
                    self.push_content(ax, cy - 10.0, width, 20.0, hit);
                }
            }
            if let Some(progress) = self.downloads.get(&t.id) {
                c.circle(dl_x, cy, 8.0, ink.line);
                c.circle(dl_x, cy, 6.5, ink.p.surface);
                let mut b = tiny_skia::PathBuilder::new();
                let steps = 24;
                for k in 0..=steps {
                    let a = (-90.0 + 360.0 * progress.max(0.04) * k as f32 / steps as f32).to_radians();
                    let (px, py) = (dl_x + 8.0 * a.cos(), cy + 8.0 * a.sin());
                    if k == 0 { b.move_to(px, py) } else { b.line_to(px, py) }
                }
                if let Some(path) = b.finish() {
                    c.stroke_path(&path, 2.0, ink.p.primary);
                }
            } else if self.downloaded.contains(&t.id) {
                icons::draw(c, Icon::Downloaded, dl_x, cy, 16.0, ink.p.primary);
            }
            let liked = self.lib.is_liked(&t.id);
            if liked || row_hovered {
                let hit = Hit::RowLike(list, i);
                self.icon_button(c, ink, if liked { Icon::HeartFilled } else { Icon::Heart }, like_x, cy, 16.0, hit, if liked { ink.p.primary } else { ink.p.on_surface_variant }, true);
            }
            if t.duration > 0 {
                c.text(&ink.f, &fmt_time(t.duration as f64), time_x, cy, 13.0, Weight::Regular, Align::End, ink.p.on_surface_variant);
            }
            if row_hovered {
                self.icon_button(c, ink, Icon::More, more_x, cy, 16.0, Hit::RowMore(list, i), ink.p.on_surface, true);
            }
            y += ROW_H;
        }
        y - y0
    }

    // ------------------------------------------------------------ cards

    fn card_columns(w: f32) -> (usize, f32) {
        let cols = (((w + GAP) / (MIN_CARD + GAP)).floor() as usize).max(1);
        (cols, (w - GAP * (cols - 1) as f32) / cols as f32)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card(&self, c: &mut Canvas, ink: &Ink, x: f32, y: f32, cw: f32, art: &str, title: &str, subtitle: &str, round: bool, hit: Hit) -> f32 {
        let h = cw + 64.0;
        let hovered = self.hovered(hit);
        if hovered {
            c.rounded_rect(x - 8.0, y - 8.0, cw + 16.0, h + 8.0, 8.0, ink.hover);
        }
        self.draw_art(c, ink, art, x, y, cw, if round { cw / 2.0 } else { 6.0 }, if round { Icon::Radio } else { Icon::Play });
        if hovered {
            let (bx, by) = (x + cw - 30.0, y + cw - 30.0);
            c.circle(bx, by + 1.5, 23.0, Color { a: 0.25, ..Color::from_u8(0, 0, 0) });
            c.circle(bx, by, 22.0, ink.accent);
            icons::draw(c, Icon::Play, bx + 1.0, by, 20.0, ink.on_accent);
        }
        let title = Canvas::ellipsize(&ink.f, title, 14.0, Weight::Medium, cw);
        c.text(&ink.f, &title, x, y + cw + 20.0, 14.0, Weight::Medium, Align::Start, ink.p.on_surface);
        let subtitle = Canvas::ellipsize(&ink.f, subtitle, 12.0, Weight::Regular, cw);
        c.text(&ink.f, &subtitle, x, y + cw + 40.0, 12.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
        self.push_content(x - 8.0, y - 8.0, cw + 16.0, h + 8.0, hit);
        h
    }

    /// Tiles in rows; `rows` limits how many rows are shown.
    fn draw_cards(&self, c: &mut Canvas, ink: &Ink, which: Cards, x0: f32, y0: f32, w: f32, rows: usize) -> f32 {
        let cards = self.cards(which);
        let (cols, cw) = Self::card_columns(w);
        let mut height = 0.0;
        for (i, card) in cards.iter().enumerate().take(cols * rows) {
            let (col, row) = (i % cols, i / cols);
            let x = x0 + col as f32 * (cw + GAP);
            let y = y0 + row as f32 * (cw + 64.0 + GAP);
            let round = card.kind == "artist";
            let h = self.draw_card(c, ink, x, y, cw, &card.art, &card.title, &card.subtitle, round, Hit::Card(which, i));
            height = (y - y0) + h + GAP;
        }
        height
    }

    fn draw_song_cards(&self, c: &mut Canvas, ink: &Ink, list: List, x0: f32, y0: f32, w: f32) -> f32 {
        let tracks = self.tracks(list);
        let (cols, cw) = Self::card_columns(w);
        let mut height = 0.0;
        for (i, t) in tracks.iter().enumerate().take(cols) {
            let x = x0 + i as f32 * (cw + GAP);
            height = self.draw_card(c, ink, x, y0, cw, &t.art, &t.title, &t.artists, false, Hit::SongCard(list, i)) + GAP;
        }
        height
    }

    // ------------------------------------------------------------ pages

    fn draw_home(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        c.text(&ink.f, &self.greeting, x0, y + 20.0, 28.0, Weight::Medium, Align::Start, ink.p.on_surface);
        y += 60.0;

        // Shortcuts: Liked Songs and recently visited albums, artists and playlists.
        let shortcuts = 1 + self.lib.recent_cards.len().min(7);
        let cols = if w > 900.0 { 4 } else if w > 560.0 { 2 } else { 1 };
        let tw = (w - 12.0 * (cols - 1) as f32) / cols as f32;
        for i in 0..shortcuts {
            let (col, row) = (i % cols, i / cols);
            let (x, ty) = (x0 + col as f32 * (tw + 12.0), y + row as f32 * 68.0);
            let (hit, title) = if i == 0 {
                (Hit::Liked, "Liked Songs".to_string())
            } else {
                (Hit::Card(Cards::Recent, i - 1), self.lib.recent_cards[i - 1].title.clone())
            };
            panel(c, ink, x, ty, tw, 56.0, 6.0);
            if self.hovered(hit) {
                c.rounded_rect(x, ty, tw, 56.0, 6.0, ink.hover);
            }
            if i == 0 {
                c.corners_rect(x, ty, 56.0, 56.0, [6.0, 0.0, 0.0, 6.0], ink.accent);
                icons::draw(c, Icon::HeartFilled, x + 28.0, ty + 28.0, 22.0, ink.on_accent);
            } else {
                let card = &self.lib.recent_cards[i - 1];
                let radius = if card.kind == "artist" { 28.0 } else { 6.0 };
                self.draw_art(c, ink, &card.art, x, ty, 56.0, radius, Icon::Play);
            }
            let title = Canvas::ellipsize(&ink.f, &title, 14.0, Weight::Medium, tw - 80.0);
            c.text(&ink.f, &title, x + 70.0, ty + 28.0, 14.0, Weight::Medium, Align::Start, ink.p.on_surface);
            self.push_content(x, ty, tw, 56.0, hit);
        }
        y += shortcuts.div_ceil(cols) as f32 * 68.0 + 24.0;

        if !self.lib.recent.is_empty() {
            y += self.section_title(c, ink, x0, y, "Recently played");
            y += self.draw_song_cards(c, ink, List::Recent, x0, y, w) + 12.0;
        }
        match &self.home {
            None => {
                self.spinner(c, x0 + w / 2.0, y + 60.0, 14.0, ink.p.primary);
                y += 140.0;
            }
            Some(Err(e)) => {
                self.message(c, ink, x0, w, y + 50.0, "Couldn't load your home feed", e, true);
                let bw = 120.0;
                let bx = x0 + (w - bw) / 2.0;
                let hit = Hit::RetryHome;
                c.rounded_rect(bx, y + 96.0, bw, 36.0, 18.0, if self.hovered(hit) { ink.accent.layer(ink.on_accent, 0.12) } else { ink.accent });
                c.text(&ink.f, "Try again", bx + bw / 2.0, y + 114.0, 14.0, Weight::Medium, Align::Center, ink.on_accent);
                self.push_content(bx, y + 96.0, bw, 36.0, hit);
                y += 160.0;
            }
            Some(Ok(sections)) => {
                for (i, section) in sections.iter().enumerate() {
                    y += self.section_title(c, ink, x0, y, &section.title);
                    if !section.songs.is_empty() {
                        y += self.draw_song_cards(c, ink, List::Home(i), x0, y, w);
                    }
                    if !section.cards.is_empty() {
                        y += self.draw_cards(c, ink, Cards::Home(i), x0, y, w, 1);
                    }
                    y += 12.0;
                }
            }
        }
        y - start
    }

    fn draw_search(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        // Scope chips.
        let mut cx = x0;
        for (i, (label, _)) in SCOPES.iter().enumerate() {
            let cw = Canvas::text_width(&ink.f, label, 13.0, Weight::Medium) + 28.0;
            let active = i == self.search.scope;
            let hit = Hit::Scope(i);
            if active {
                c.rounded_rect(cx, y, cw, 32.0, 16.0, ink.accent);
            } else {
                panel(c, ink, cx, y, cw, 32.0, 16.0);
                if self.hovered(hit) {
                    c.rounded_rect(cx, y, cw, 32.0, 16.0, ink.hover);
                }
            }
            let text = if active { ink.on_accent } else { ink.p.on_surface };
            c.text(&ink.f, label, cx + cw / 2.0, y + 16.0, 13.0, Weight::Medium, Align::Center, text);
            self.push_content(cx, y, cw, 32.0, hit);
            cx += cw + 8.0;
        }
        y += 52.0;

        match &self.search.status {
            Status::Idle => {
                if self.lib.searches.is_empty() {
                    self.message(c, ink, x0, w, y + 80.0, "Find something to play", "Search for songs, artists, albums and playlists", false);
                    return 200.0;
                }
                y += self.section_title(c, ink, x0, y, "Recent searches");
                for (i, query) in self.lib.searches.iter().enumerate() {
                    let hit = Hit::RecentSearch(i);
                    if self.hovered(hit) {
                        c.rounded_rect(x0, y, w, 44.0, 6.0, ink.hover);
                    }
                    c.symbol(Symbol::Search, x0 + 22.0, y + 22.0, 16.0, ink.p.on_surface_variant);
                    c.text(&ink.f, query, x0 + 48.0, y + 22.0, 14.0, Weight::Regular, Align::Start, ink.p.on_surface);
                    self.push_content(x0, y, w, 44.0, hit);
                    y += 44.0;
                }
                return y - start;
            }
            Status::Loading if self.search.results.songs.is_empty() && self.search.results.artists.is_empty() => {
                self.spinner(c, x0 + w / 2.0, y + 60.0, 14.0, ink.p.primary);
                return 160.0;
            }
            Status::Failed(e) => {
                self.message(c, ink, x0, w, y + 60.0, "Search didn't work", e, true);
                return 160.0;
            }
            _ => {}
        }
        let r = &self.search.results;
        if r.songs.is_empty() && r.artists.is_empty() && r.albums.is_empty() && r.playlists.is_empty() {
            self.message(c, ink, x0, w, y + 60.0, &format!("No results for “{}”", self.search.query), "Check the spelling, or try fewer words", false);
            return 160.0;
        }
        match SCOPES[self.search.scope].1 {
            "songs" => y += self.draw_tracks(c, ink, List::Search, &r.songs, 0..r.songs.len(), x0, y, w, true),
            "artists" => y += self.draw_cards(c, ink, Cards::Artists, x0, y, w, 100),
            "albums" => y += self.draw_cards(c, ink, Cards::Albums, x0, y, w, 100),
            "playlists" => y += self.draw_cards(c, ink, Cards::Playlists, x0, y, w, 100),
            _ => {
                // Top result beside the first few songs, when there's room.
                let wide = w > 760.0;
                let top_w = if wide { (w * 0.4).min(420.0) } else { w };
                let top_y = y;
                y += self.section_title(c, ink, x0, y, "Top result");
                if let Some(top) = self.top_result() {
                    let hit = Hit::TopResult;
                    let box_h = 220.0;
                    panel(c, ink, x0, y, top_w, box_h, 8.0);
                    if self.hovered(hit) {
                        c.rounded_rect(x0, y, top_w, box_h, 8.0, ink.hover);
                    }
                    let (art, title, sub, round) = match &top {
                        Top::Artist(card) => (card.art.clone(), card.title.clone(), "Artist".to_string(), true),
                        Top::Song(i) => {
                            let t = &r.songs[*i];
                            (t.art.clone(), t.title.clone(), format!("Song · {}", t.artists), false)
                        }
                    };
                    self.draw_art(c, ink, &art, x0 + 20.0, y + 20.0, 96.0, if round { 48.0 } else { 6.0 }, Icon::Play);
                    let title = Canvas::ellipsize(&ink.f, &title, 26.0, Weight::Medium, top_w - 40.0);
                    c.text(&ink.f, &title, x0 + 20.0, y + 150.0, 26.0, Weight::Medium, Align::Start, ink.p.on_surface);
                    let sub = Canvas::ellipsize(&ink.f, &sub, 13.0, Weight::Regular, top_w - 40.0);
                    c.text(&ink.f, &sub, x0 + 20.0, y + 184.0, 13.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
                    if self.hovered(hit) {
                        c.circle(x0 + top_w - 44.0, y + box_h - 44.0, 24.0, ink.accent);
                        icons::draw(c, Icon::Play, x0 + top_w - 43.0, y + box_h - 44.0, 22.0, ink.on_accent);
                    }
                    self.push_content(x0, y, top_w, box_h, hit);
                    y += box_h + 24.0;
                }
                if !r.songs.is_empty() {
                    let (sx, sw, sy) = if wide { (x0 + top_w + GAP, w - top_w - GAP, top_y) } else { (x0, w, y) };
                    let mut yy = sy + self.section_title(c, ink, sx, sy, "Songs");
                    yy += self.draw_tracks(c, ink, List::Search, &r.songs, 0..4, sx, yy, sw, true);
                    y = y.max(yy + 24.0);
                }
                for (title, which, empty) in [
                    ("Artists", Cards::Artists, r.artists.is_empty()),
                    ("Albums", Cards::Albums, r.albums.is_empty()),
                    ("Playlists", Cards::Playlists, r.playlists.is_empty()),
                ] {
                    if !empty {
                        y += self.section_title(c, ink, x0, y, title);
                        y += self.draw_cards(c, ink, which, x0, y, w, 1);
                    }
                }
            }
        }
        y - start
    }

    /// The big header of album, artist, playlist and library pages.
    #[allow(clippy::too_many_arguments)]
    fn draw_header(&self, c: &mut Canvas, ink: &Ink, x0: f32, y: f32, w: f32, art: HeaderArt, kind: &str, title: &str, subtitle: &str, title_hit: Option<Hit>) -> f32 {
        let size = if w > 600.0 { 192.0 } else { 128.0 };
        match art {
            HeaderArt::Url(url, round) => {
                self.draw_art(c, ink, &url, x0, y, size, if round { size / 2.0 } else { 8.0 }, if round { Icon::Radio } else { Icon::Play })
            }
            HeaderArt::Icon(icon) => {
                c.rounded_rect(x0, y, size, size, 8.0, ink.accent);
                icons::draw(c, icon, x0 + size / 2.0, y + size / 2.0, size * 0.4, ink.on_accent);
            }
            HeaderArt::Mosaic(urls) => {
                if urls.len() >= 4 {
                    let half = size / 2.0;
                    for (k, url) in urls.iter().take(4).enumerate() {
                        let (ax, ay) = (x0 + (k % 2) as f32 * half, y + (k / 2) as f32 * half);
                        self.draw_art(c, ink, url, ax, ay, half, 0.0, Icon::Play);
                    }
                } else if let Some(url) = urls.first() {
                    self.draw_art(c, ink, url, x0, y, size, 8.0, Icon::Play);
                } else {
                    panel(c, ink, x0, y, size, size, 8.0);
                    c.symbol(Symbol::Music, x0 + size / 2.0, y + size / 2.0, size * 0.35, ink.p.on_surface_variant);
                }
            }
        }
        let tx = x0 + size + 24.0;
        let tw = w - size - 24.0;
        c.text(&ink.f, kind, tx, y + size - 92.0, 12.0, Weight::Medium, Align::Start, ink.p.on_surface);
        let mut font = 40.0;
        while font > 22.0 && Canvas::text_width(&ink.f, title, font, Weight::Medium) > tw {
            font -= 2.0;
        }
        if let (Some(Hit::Rename), Some(editor)) = (title_hit, &self.renaming) {
            draw_field(c, ink, editor, tx, y + size - 74.0, tw.min(420.0), true);
        } else {
            let shown = Canvas::ellipsize(&ink.f, title, font, Weight::Medium, tw);
            let width = c.text(&ink.f, &shown, tx, y + size - 52.0, font, Weight::Medium, Align::Start, ink.p.on_surface);
            if let Some(hit) = title_hit {
                self.push_content(tx, y + size - 76.0, width, 48.0, hit);
            }
        }
        let sub = Canvas::ellipsize(&ink.f, subtitle, 13.0, Weight::Regular, tw);
        let sub_hit = Hit::HeaderArtist;
        let has_artist = self.collection(self.page()).is_some_and(|c| !c.artist_id.is_empty() && c.kind == "album");
        let color = if has_artist && self.hovered(sub_hit) { ink.p.on_surface } else { ink.p.on_surface_variant };
        let width = c.text(&ink.f, &sub, tx, y + size - 14.0, 13.0, Weight::Regular, Align::Start, color);
        if has_artist {
            self.push_content(tx, y + size - 24.0, width, 20.0, sub_hit);
        }
        size + 24.0
    }

    /// Play, shuffle and friends under a header.
    fn draw_actions(&self, c: &mut Canvas, ink: &Ink, x0: f32, y: f32, extra: &[(Icon, Hit)], tracks: &[Track]) -> f32 {
        let cy = y + 32.0;
        let playing_this = self.playing
            && !tracks.is_empty()
            && self.unshuffled.as_ref().unwrap_or(&self.queue).iter().map(|t| &t.id).eq(tracks.iter().map(|t| &t.id));
        let hit = Hit::PlayAll;
        c.circle(x0 + 28.0, cy, 28.0, if self.hovered(hit) { ink.accent.layer(ink.on_accent, 0.12) } else { ink.accent });
        icons::draw(c, if playing_this { Icon::Pause } else { Icon::Play }, x0 + 29.0, cy, 24.0, ink.on_accent);
        self.push_content(x0, cy - 28.0, 56.0, 56.0, hit);
        let mut x = x0 + 92.0;
        for &(icon, hit) in [(Icon::Shuffle, Hit::ShuffleAll)].iter().chain(extra) {
            self.icon_button(c, ink, icon, x, cy, 24.0, hit, ink.p.on_surface_variant, true);
            x += 48.0;
        }
        72.0
    }

    fn draw_collection_page(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        let Page::Remote(kind, id) = self.page().clone() else { return 0.0 };
        match self.remote.get(&(kind.clone(), id)) {
            None | Some(Remote::Loading) => {
                self.spinner(c, x0 + w / 2.0, y + 120.0, 16.0, ink.p.primary);
                return 240.0;
            }
            Some(Remote::Failed(e)) => {
                self.message(c, ink, x0, w, y + 100.0, "Couldn't open this", e, true);
                return 200.0;
            }
            Some(Remote::Ready(col)) => {
                let label = match kind.as_str() {
                    "artist" => "Artist",
                    "album" => col.subtitle.split(" · ").next().unwrap_or("Album"),
                    _ => "Playlist",
                };
                let sub = if kind == "album" {
                    let rest: Vec<&str> = col.subtitle.split(" · ").skip(1).collect();
                    format!("{} · {}, {}", rest.join(" · "), songs(col.tracks.len()), total_time(&col.tracks))
                } else {
                    col.subtitle.clone()
                };
                y += self.draw_header(c, ink, x0, y, w, HeaderArt::Url(col.art.clone(), kind == "artist"), label, &col.title, &sub, None);
                let mut extra = vec![(Icon::Download, Hit::DownloadAll)];
                if kind != "artist" {
                    extra.push((Icon::Plus, Hit::Save));
                }
                extra.push((Icon::Radio, Hit::Radio));
                y += self.draw_actions(c, ink, x0, y, &extra, &col.tracks);
                if kind == "artist" {
                    if !col.tracks.is_empty() {
                        y += self.section_title(c, ink, x0, y, "Popular");
                        y += self.draw_tracks(c, ink, List::Page, &col.tracks, 0..col.tracks.len(), x0, y, w, true) + 24.0;
                    }
                    for (title, which, empty) in [
                        ("Albums", Cards::PageAlbums, col.albums.is_empty()),
                        ("Singles and EPs", Cards::PageSingles, col.singles.is_empty()),
                        ("Fans also like", Cards::PageRelated, col.related.is_empty()),
                    ] {
                        if !empty {
                            y += self.section_title(c, ink, x0, y, title);
                            y += self.draw_cards(c, ink, which, x0, y, w, 2);
                        }
                    }
                } else {
                    y += self.draw_tracks(c, ink, List::Page, &col.tracks, 0..col.tracks.len(), x0, y, w, kind != "album");
                }
            }
        }
        y - start
    }

    fn draw_library_page(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        match self.page().clone() {
            Page::Liked => {
                let t = &self.lib.liked;
                y += self.draw_header(c, ink, x0, y, w, HeaderArt::Icon(Icon::HeartFilled), "Playlist", "Liked Songs", &format!("{} · {}", songs(t.len()), total_time(t)), None);
                y += self.draw_actions(c, ink, x0, y, &[(Icon::Download, Hit::DownloadAll)], t);
                if t.is_empty() {
                    self.message(c, ink, x0, w, y + 40.0, "Songs you like will appear here", "Save songs by tapping the heart", false);
                    y += 100.0;
                }
                y += self.draw_tracks(c, ink, List::Page, t, 0..t.len(), x0, y, w, true);
            }
            Page::Playlist(p) => {
                let Some(list) = self.lib.playlists.get(p) else { return 0.0 };
                let mut urls: Vec<String> = Vec::new();
                for t in &list.tracks {
                    if !t.art.is_empty() && !urls.contains(&t.art) {
                        urls.push(t.art.clone());
                    }
                    if urls.len() == 4 {
                        break;
                    }
                }
                let sub = format!("{} · {}", songs(list.tracks.len()), total_time(&list.tracks));
                y += self.draw_header(c, ink, x0, y, w, HeaderArt::Mosaic(urls), "Playlist", &list.name, &sub, Some(Hit::Rename));
                y += self.draw_actions(c, ink, x0, y, &[(Icon::Download, Hit::DownloadAll), (Icon::Trash, Hit::Delete)], &list.tracks);
                if list.tracks.is_empty() {
                    self.message(c, ink, x0, w, y + 40.0, "Let's find something for your playlist", "Right-click any song and choose Add to playlist", false);
                    y += 100.0;
                }
                y += self.draw_tracks(c, ink, List::Page, &list.tracks, 0..list.tracks.len(), x0, y, w, true);
            }
            Page::Downloads => {
                let tracks = &self.offline;
                let sub = format!("{} · saved in {}", songs(tracks.len()), tilde(&self.lib.settings.folder));
                y += self.draw_header(c, ink, x0, y, w, HeaderArt::Icon(Icon::Download), "Offline", "Downloads", &sub, None);
                let cy = y + 32.0;
                y += self.draw_actions(c, ink, x0, y, &[], tracks);
                let hit = Hit::OpenFolder;
                if self.hovered(hit) {
                    c.circle(x0 + 140.0, cy, 20.0, ink.hover);
                }
                c.symbol(Symbol::Folder, x0 + 140.0, cy, 22.0, ink.p.on_surface_variant);
                self.push_content(x0 + 120.0, cy - 20.0, 40.0, 40.0, hit);
                if !self.downloads.is_empty() {
                    let text = format!("Downloading {}…", songs(self.downloads.len()));
                    c.text(&ink.f, &text, x0 + 176.0, cy, 13.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
                }
                if tracks.is_empty() {
                    self.message(c, ink, x0, w, y + 40.0, "No downloads yet", "Use the download button on any song, album or playlist", false);
                    y += 100.0;
                }
                y += self.draw_tracks(c, ink, List::Page, tracks, 0..tracks.len(), x0, y, w, true);
            }
            _ => {}
        }
        y - start
    }

    fn draw_queue(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        c.text(&ink.f, "Queue", x0, y + 20.0, 28.0, Weight::Medium, Align::Start, ink.p.on_surface);
        y += 64.0;
        if self.queue.is_empty() {
            self.message(c, ink, x0, w, y + 40.0, "Nothing in the queue", "Play something and it shows up here", false);
            return 160.0;
        }
        y += self.section_title(c, ink, x0, y, "Now playing");
        y += self.draw_tracks(c, ink, List::Queue, &self.queue, self.pos..self.pos + 1, x0, y, w, true) + 20.0;
        if self.pos + 1 < self.queue.len() {
            y += self.section_title(c, ink, x0, y, "Next up");
            y += self.draw_tracks(c, ink, List::Queue, &self.queue, self.pos + 1..self.queue.len(), x0, y, w, true);
        }
        if self.lib.settings.autoplay {
            y += 16.0;
            c.text(&ink.f, "Autoplay adds similar songs when the queue runs out", x0, y, 12.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
            y += 24.0;
        }
        y - start
    }

    fn draw_settings(&self, c: &mut Canvas, ink: &Ink, x0: f32, mut y: f32, w: f32) -> f32 {
        let start = y;
        c.text(&ink.f, "Settings", x0, y + 20.0, 28.0, Weight::Medium, Align::Start, ink.p.on_surface);
        y += 72.0;
        let row = |c: &mut Canvas, y: f32, title: &str, detail: &str| {
            c.text(&ink.f, title, x0, y + 16.0, 14.0, Weight::Medium, Align::Start, ink.p.on_surface);
            let detail = Canvas::ellipsize(&ink.f, detail, 12.0, Weight::Regular, w - 260.0);
            c.text(&ink.f, &detail, x0, y + 38.0, 12.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
        };
        let chip = |c: &mut Canvas, y: f32, label: &str, hit: Hit, active: bool| {
            let cw = Canvas::text_width(&ink.f, label, 13.0, Weight::Medium) + 32.0;
            let x = x0 + w - cw;
            let text = if active { ink.on_accent } else { ink.p.on_surface };
            if active {
                c.rounded_rect(x, y + 10.0, cw, 34.0, 17.0, ink.accent);
            } else {
                panel(c, ink, x, y + 10.0, cw, 34.0, 17.0);
            }
            if self.hovered(hit) {
                c.rounded_rect(x, y + 10.0, cw, 34.0, 17.0, ink.hover);
            }
            c.text(&ink.f, label, x + cw / 2.0, y + 27.0, 13.0, Weight::Medium, Align::Center, text);
            self.push_content(x, y + 10.0, cw, 34.0, hit);
        };

        row(c, y, "Autoplay", "When your music ends, keep playing similar songs");
        c.toggle(x0 + w - 44.0, y + 27.0, self.lib.settings.autoplay, true, self.hovered(Hit::Autoplay), ink.p.controls());
        self.push_content(x0 + w - 64.0, y + 10.0, 64.0, 34.0, Hit::Autoplay);
        y += 72.0;

        row(c, y, "Download folder", &tilde(&self.lib.settings.folder));
        chip(c, y, "Change", Hit::Folder, false);
        y += 72.0;

        row(c, y, "Download format", "m4a keeps YouTube's audio as-is; mp3 plays everywhere");
        let mut x = x0 + w;
        for (i, format) in FORMATS.iter().enumerate().rev() {
            let sw = 64.0;
            x -= sw;
            let selected = self.lib.settings.format == *format;
            let (fill, text) = if selected { (ink.accent, ink.on_accent) } else { (ink.p.surface, ink.p.on_surface) };
            c.segment_rect(x, y + 10.0, sw, 34.0, i == 0, i + 1 == FORMATS.len(), fill);
            if self.hovered(Hit::Format(i)) && !selected {
                c.segment_rect(x, y + 10.0, sw, 34.0, i == 0, i + 1 == FORMATS.len(), ink.hover);
            }
            c.text(&ink.f, format, x + sw / 2.0, y + 27.0, 13.0, Weight::Medium, Align::Center, text);
            self.push_content(x, y + 10.0, sw, 34.0, Hit::Format(i));
        }
        c.rounded_rect_outline(x0 + w - 64.0 * FORMATS.len() as f32, y + 10.0, 64.0 * FORMATS.len() as f32, 34.0, 17.0, 1.0, ink.line);
        y += 72.0;

        let browser = self
            .lib
            .settings
            .cookies
            .as_ref()
            .and_then(|spec| self.browsers.iter().find(|(_, s)| s == spec).map(|(l, _)| l.clone()))
            .unwrap_or_else(|| "Off".into());
        row(c, y, "YouTube sign-in", "Only used when YouTube asks to confirm you're not a bot: borrows a browser's login");
        if self.browsers.is_empty() {
            c.text(&ink.f, "No browser found", x0 + w, y + 27.0, 13.0, Weight::Regular, Align::End, ink.p.on_surface_variant);
        } else {
            chip(c, y, &format!("Cookies: {browser}"), Hit::Cookies, self.lib.settings.cookies.is_some());
        }
        y += 72.0;
        y - start
    }

    fn draw_setup(&self, c: &mut Canvas, ink: &Ink, x0: f32, y: f32, w: f32, h: f32) {
        let cy = y + h / 2.0 - 60.0;
        let (title, detail, error) = match &self.setup {
            Setup::Installing => ("Setting up Cadence…", "Downloading the YouTube Music libraries. This takes a minute.".to_string(), false),
            Setup::Failed(e) => ("Setup didn't finish", e.clone(), true),
            _ => ("One more step", "Cadence needs ytmusicapi and yt-dlp (about 30 MB, kept in ~/.local/share/lumen-cadence)".to_string(), false),
        };
        self.message(c, ink, x0, w, cy, title, &detail, error);
        if matches!(self.setup, Setup::Installing) {
            self.spinner(c, x0 + w / 2.0, cy + 84.0, 14.0, ink.p.primary);
        } else {
            let bw = 140.0;
            let bx = x0 + (w - bw) / 2.0;
            let hit = Hit::Install;
            c.rounded_rect(bx, cy + 64.0, bw, 40.0, 20.0, if self.hovered(hit) { ink.accent.layer(ink.on_accent, 0.12) } else { ink.accent });
            let label = if matches!(self.setup, Setup::Missing) { "Set up" } else { "Try again" };
            c.text(&ink.f, label, bx + bw / 2.0, cy + 84.0, 14.0, Weight::Medium, Align::Center, ink.on_accent);
            self.push(bx, cy + 64.0, bw, 40.0, hit);
        }
    }

    // ------------------------------------------------------------ chrome

    fn draw_sidebar(&self, c: &mut Canvas, ink: &Ink, sw: f32, h: f32, _scale: f32) {
        let bottom = h - BAR_H;
        c.rounded_rect(0.0, 0.0, sw, bottom, 0.0, ink.p.surface);
        c.line(sw - 0.5, 0.0, sw - 0.5, bottom, 1.0, ink.line);
        self.push(0.0, 0.0, sw, bottom, Hit::Blank);
        let compact = sw < SIDEBAR_W;

        let page = self.page();
        let mut y = 12.0;
        let nav = |c: &mut Canvas, y: f32, icon: NavIcon, label: &str, hit: Hit, active: bool| {
            if active {
                c.rounded_rect(8.0, y, sw - 16.0, 40.0, 8.0, ink.selected);
            } else if self.hovered(hit) {
                c.rounded_rect(8.0, y, sw - 16.0, 40.0, 8.0, ink.hover);
            }
            let color = if active { ink.p.on_secondary_container } else { ink.p.on_surface };
            let ix = if compact { sw / 2.0 } else { 32.0 };
            match icon {
                NavIcon::Icon(icon) => icons::draw(c, icon, ix, y + 20.0, 20.0, color),
                NavIcon::Symbol(symbol) => c.symbol(symbol, ix, y + 20.0, 20.0, color),
            }
            if !compact {
                c.text(&ink.f, label, 56.0, y + 20.0, 14.0, Weight::Medium, Align::Start, color);
            }
            self.push(8.0, y, sw - 16.0, 40.0, hit);
        };
        nav(c, y, NavIcon::Icon(if *page == Page::Home { Icon::HomeFilled } else { Icon::Home }), "Home", Hit::Home, *page == Page::Home);
        y += 44.0;
        nav(c, y, NavIcon::Symbol(Symbol::Search), "Search", Hit::SearchNav, *page == Page::Search);
        y += 56.0;

        c.line(16.0, y - 8.0, sw - 16.0, y - 8.0, 1.0, ink.p.outline_variant.with_alpha(0.5));
        if !compact {
            icons::draw(c, Icon::Library, 32.0, y + 16.0, 20.0, ink.p.on_surface_variant);
            c.text(&ink.f, "Your Library", 56.0, y + 16.0, 14.0, Weight::Medium, Align::Start, ink.p.on_surface_variant);
            self.icon_button(c, ink, Icon::Plus, sw - 32.0, y + 16.0, 18.0, Hit::NewPlaylist, ink.p.on_surface_variant, false);
            y += 40.0;
        } else {
            self.icon_button(c, ink, Icon::Plus, sw / 2.0, y + 16.0, 18.0, Hit::NewPlaylist, ink.p.on_surface_variant, false);
            y += 40.0;
        }

        // Library entries: Liked Songs, Downloads, then playlists.
        let entry = |c: &mut Canvas, y: f32, title: &str, sub: &str, hit: Hit, active: bool, art: EntryArt| {
            if active {
                c.rounded_rect(8.0, y, sw - 16.0, 56.0, 8.0, ink.selected);
            } else if self.hovered(hit) {
                c.rounded_rect(8.0, y, sw - 16.0, 56.0, 8.0, ink.hover);
            }
            let ax = if compact { (sw - 44.0) / 2.0 } else { 16.0 };
            match art {
                EntryArt::Icon(icon) => {
                    c.rounded_rect(ax, y + 6.0, 44.0, 44.0, 6.0, ink.accent);
                    icons::draw(c, icon, ax + 22.0, y + 28.0, 20.0, ink.on_accent);
                }
                EntryArt::Url(url) => self.draw_art(c, ink, &url, ax, y + 6.0, 44.0, 6.0, Icon::Play),
                EntryArt::Letter(letter) => {
                    panel(c, ink, ax, y + 6.0, 44.0, 44.0, 6.0);
                    c.text(&ink.f, &letter, ax + 22.0, y + 28.0, 18.0, Weight::Medium, Align::Center, ink.p.on_surface_variant);
                }
            }
            if !compact {
                let tw = sw - 92.0;
                let title = Canvas::ellipsize(&ink.f, title, 14.0, Weight::Regular, tw);
                c.text(&ink.f, &title, 72.0, y + 19.0, 14.0, if active { Weight::Medium } else { Weight::Regular }, Align::Start, if active { ink.p.on_secondary_container } else { ink.p.on_surface });
                let sub = Canvas::ellipsize(&ink.f, sub, 12.0, Weight::Regular, tw);
                c.text(&ink.f, &sub, 72.0, y + 38.0, 12.0, Weight::Regular, Align::Start, if active { ink.p.on_secondary_container } else { ink.p.on_surface_variant });
            }
            self.push(8.0, y, sw - 16.0, 56.0, hit);
        };
        entry(c, y, "Liked Songs", &format!("Playlist · {}", songs(self.lib.liked.len())), Hit::Liked, *page == Page::Liked, EntryArt::Icon(Icon::HeartFilled));
        y += 60.0;
        entry(c, y, "Downloads", &songs(self.lib.downloads.len()), Hit::Downloads, *page == Page::Downloads, EntryArt::Icon(Icon::Download));
        y += 60.0;
        let settings_y = bottom - 52.0;
        for (i, list) in self.lib.playlists.iter().enumerate() {
            if y + 56.0 > settings_y - 4.0 {
                break;
            }
            let art = list.tracks.iter().find(|t| !t.art.is_empty()).map(|t| EntryArt::Url(t.art.clone()));
            let letter = list.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            entry(c, y, &list.name, &format!("Playlist · {}", songs(list.tracks.len())), Hit::Playlist(i), *page == Page::Playlist(i), art.unwrap_or(EntryArt::Letter(letter)));
            y += 60.0;
        }
        nav(c, settings_y, NavIcon::Symbol(Symbol::Settings), "Settings", Hit::Settings, *page == Page::Settings);
    }

    fn draw_top(&self, c: &mut Canvas, ink: &Ink, x0: f32, w: f32) {
        c.rounded_rect(x0, 0.0, w, TOP_H, 0.0, ink.p.surface);
        if self.view().scroll > 0.0 {
            c.line(x0, TOP_H - 0.5, x0 + w, TOP_H - 0.5, 1.0, ink.line);
        }
        self.push(x0, 0.0, w, TOP_H, Hit::Blank);
        let back = self.stack.len() > 1;
        let hit = Hit::Back;
        c.circle(x0 + 36.0, 32.0, 16.5, ink.line);
        c.circle(x0 + 36.0, 32.0, 15.5, if back && self.hovered(hit) { ink.p.surface.layer(ink.selected, 0.3) } else { ink.p.surface });
        c.symbol(Symbol::ArrowLeft, x0 + 36.0, 32.0, 16.0, if back { ink.p.on_surface } else { ink.p.on_surface_variant.with_alpha(0.5) });
        if back {
            self.push(x0 + 18.0, 14.0, 36.0, 36.0, hit);
        }
        if *self.page() == Page::Search {
            let fx = x0 + 68.0;
            let fw = (w - 68.0 - PAD).min(480.0);
            let fy = 14.0;
            draw_field(c, ink, &self.search.field, fx, fy, fw, self.search.focused);
            if self.search.field.text.is_empty() {
                c.text(&ink.f, "What do you want to play?", fx + 18.0, fy + 18.0, 13.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
            }
            self.push(fx, fy, fw, 36.0, Hit::Field);
            if !self.search.field.text.is_empty() {
                if self.hovered(Hit::ClearField) {
                    c.circle(fx + fw - 20.0, fy + 18.0, 13.0, ink.hover);
                }
                self.push(fx + fw - 34.0, fy + 4.0, 28.0, 28.0, Hit::ClearField);
                c.symbol(Symbol::Close, fx + fw - 20.0, fy + 18.0, 14.0, ink.p.on_surface_variant);
            } else {
                c.symbol(Symbol::Search, fx + fw - 22.0, fy + 18.0, 16.0, ink.p.on_surface_variant);
            }
            if self.search.status == Status::Loading && !self.search.results.songs.is_empty() {
                self.spinner(c, fx + fw + 22.0, fy + 18.0, 8.0, ink.p.primary);
            }
        }
    }

    fn draw_player(&self, c: &mut Canvas, ink: &Ink, w: f32, h: f32) {
        let top = h - BAR_H;
        c.rounded_rect(0.0, top, w, BAR_H, 0.0, ink.p.surface);
        c.line(0.0, top + 0.5, w, top + 0.5, 1.0, ink.line);
        self.push(0.0, top, w, BAR_H, Hit::Blank);
        let left_w = (w * 0.3).min(340.0);
        let cy = top + 34.0;

        // Now playing.
        if let Some(t) = self.current() {
            self.draw_art(c, ink, &t.art, 16.0, top + 16.0, 60.0, 6.0, Icon::Play);
            let tw = left_w - 92.0 - 44.0;
            let title = Canvas::ellipsize(&ink.f, &t.title, 14.0, Weight::Medium, tw);
            let hit = Hit::NowTitle;
            let width = c.text(&ink.f, &title, 90.0, top + 36.0, 14.0, Weight::Medium, Align::Start, ink.p.on_surface);
            if self.hovered(hit) && !t.album_id.is_empty() {
                c.line(90.0, top + 45.0, 90.0 + width, top + 45.0, 1.0, ink.p.on_surface);
            }
            self.push(90.0, top + 26.0, width, 20.0, hit);
            let artists = Canvas::ellipsize(&ink.f, &t.artists, 12.0, Weight::Regular, tw);
            let hit = Hit::NowArtist;
            let color = if self.hovered(hit) { ink.p.on_surface } else { ink.p.on_surface_variant };
            let width = c.text(&ink.f, &artists, 90.0, top + 57.0, 12.0, Weight::Regular, Align::Start, color);
            self.push(90.0, top + 48.0, width, 18.0, hit);
            let liked = self.lib.is_liked(&t.id);
            self.icon_button(c, ink, if liked { Icon::HeartFilled } else { Icon::Heart }, left_w - 20.0, top + 46.0, 18.0, Hit::LikeNow, if liked { ink.p.primary } else { ink.p.on_surface_variant }, false);
        }

        // Transport.
        let mid = w / 2.0;
        let on = |active: bool| if active { ink.p.primary } else { ink.p.on_surface_variant };
        self.icon_button(c, ink, Icon::Shuffle, mid - 104.0, cy, 18.0, Hit::Shuffle, on(self.shuffle), false);
        if self.shuffle {
            c.circle(mid - 104.0, cy + 15.0, 2.0, ink.p.primary);
        }
        self.icon_button(c, ink, Icon::Prev, mid - 54.0, cy, 18.0, Hit::Prev, ink.p.on_surface, false);
        let hit = Hit::PlayPause;
        let fill = if self.hovered(hit) { ink.accent.layer(ink.on_accent, 0.12) } else { ink.accent };
        c.circle(mid, cy, 20.0, fill);
        if self.loading && self.playing {
            self.spinner(c, mid, cy, 8.0, ink.on_accent);
        } else {
            icons::draw(c, if self.playing { Icon::Pause } else { Icon::Play }, mid + if self.playing { 0.0 } else { 1.0 }, cy, 18.0, ink.on_accent);
        }
        self.push(mid - 20.0, cy - 20.0, 40.0, 40.0, hit);
        self.icon_button(c, ink, Icon::Next, mid + 54.0, cy, 18.0, Hit::Next, ink.p.on_surface, false);
        let repeat_icon = if self.repeat == Repeat::One { Icon::RepeatOne } else { Icon::Repeat };
        self.icon_button(c, ink, repeat_icon, mid + 104.0, cy, 18.0, Hit::Repeat, on(self.repeat != Repeat::Off), false);
        if self.repeat != Repeat::Off {
            c.circle(mid + 104.0, cy + 15.0, 2.0, ink.p.primary);
        }

        // Seek bar.
        let sw = (w * 0.4).min(560.0).max(160.0);
        let sx = mid - sw / 2.0;
        let sy = top + 70.0;
        self.seek_track.set((sx, sw));
        let now = self.scrubbing.unwrap_or_else(|| self.position());
        let fraction = if self.duration > 0.0 { (now / self.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        c.control_slider(sx, sy, sw, fraction, ink.p.controls(), self.duration > 0.0);
        c.text(&ink.f, &fmt_time(now), sx - 12.0, sy, 11.0, Weight::Regular, Align::End, ink.p.on_surface_variant);
        c.text(&ink.f, &fmt_time(self.duration), sx + sw + 12.0, sy, 11.0, Weight::Regular, Align::Start, ink.p.on_surface_variant);
        self.push(sx - 6.0, sy - 10.0, sw + 12.0, 20.0, Hit::Seek);

        // Queue, download, volume.
        let vw = 96.0;
        let vx = w - 24.0 - vw;
        let vy = top + BAR_H / 2.0;
        if w > 760.0 {
            self.volume_track.set((vx, vw));
            c.control_slider(vx, vy, vw, if self.muted { 0.0 } else { self.level() }, ink.p.controls(), !self.muted);
            self.push(vx - 6.0, vy - 12.0, vw + 12.0, 24.0, Hit::Volume);
            let level = if self.muted || self.level() == 0.0 { Symbol::VolumeMute } else { Symbol::VolumeLevel((self.level() * 3.0).ceil().clamp(1.0, 3.0) as u8) };
            if self.hovered(Hit::Mute) {
                c.circle(vx - 22.0, vy, 15.0, ink.hover);
            }
            c.symbol(level, vx - 22.0, vy, 18.0, ink.p.on_surface_variant);
            self.push(vx - 37.0, vy - 15.0, 30.0, 30.0, Hit::Mute);
            let qx = vx - 64.0;
            self.icon_button(c, ink, Icon::Queue, qx, vy, 18.0, Hit::QueueBtn, on(*self.page() == Page::Queue), false);
            if let Some(t) = self.current() {
                let dx = qx - 40.0;
                if let Some(progress) = self.downloads.get(&t.id) {
                    c.circle(dx, vy, 9.5, ink.line);
                    c.circle(dx, vy, 8.5, ink.p.surface);
                    c.text(&ink.f, &format!("{}", (progress * 100.0) as u32), dx, vy, 9.0, Weight::Medium, Align::Center, ink.p.primary);
                } else if self.downloaded.contains(&t.id) {
                    icons::draw(c, Icon::Downloaded, dx, vy, 18.0, ink.p.primary);
                } else {
                    self.icon_button(c, ink, Icon::Download, dx, vy, 18.0, Hit::DownloadNow, ink.p.on_surface_variant, false);
                }
            }
        } else {
            self.icon_button(c, ink, Icon::Queue, w - 32.0, vy, 18.0, Hit::QueueBtn, on(*self.page() == Page::Queue), false);
        }
    }

    /// A thin scrollbar on the right of the page; it widens under the pointer.
    fn draw_scrollbar(&self, c: &mut Canvas, ink: &Ink) {
        let (cx, top, cw, bottom) = self.content.get();
        let view = bottom - top;
        let total = self.content_h.get();
        if total <= view + 1.0 {
            self.thumb.set(None);
            return;
        }
        let track_x = cx + cw - 14.0;
        let thumb_h = (view * view / total).max(36.0);
        let max = self.max_scroll();
        let thumb_y = top + 4.0 + (view - 8.0 - thumb_h) * (self.view().scroll / max).clamp(0.0, 1.0);
        let active = self.dragging_thumb.is_some() || self.hovered(Hit::Scrollbar);
        let (tw, tx) = if active { (8.0, track_x + 1.0) } else { (4.0, track_x + 5.0) };
        if active {
            c.rounded_rect(tx - 2.0, top + 2.0, tw + 4.0, view - 4.0, (tw + 4.0) / 2.0, ink.p.surface);
            c.rounded_rect_outline(tx - 2.0, top + 2.0, tw + 4.0, view - 4.0, (tw + 4.0) / 2.0, 1.0, ink.line);
        }
        c.rounded_rect(tx, thumb_y, tw, thumb_h, tw / 2.0, ink.p.outline.with_alpha(if active { 0.8 } else { 0.5 }));
        self.thumb.set(Some((thumb_y, thumb_h, view, max)));
        self.push(track_x - 2.0, top, 16.0, view, Hit::Scrollbar);
    }

    fn draw_menu(&self, c: &mut Canvas, ink: &Ink, w: f32, h: f32) {
        let Some(menu) = &self.menu else { return };
        self.push(0.0, 0.0, w, h, Hit::Dismiss);
        let mw = 240.0;
        let item_h = 34.0;
        let mh = menu.items.len() as f32 * item_h + 12.0;
        let x = menu.x.clamp(8.0, w - mw - 8.0);
        let y = if menu.y + mh > h - 8.0 { (menu.y - mh).max(8.0) } else { menu.y };
        // Same as Files' menus and the Alt-Tab switcher: white, outlined, shadowed.
        c.shadow(x, y, mw, mh, 8.0, 8.0, Color { a: 1.0, ..Color::from_u8(0, 0, 0) });
        c.rounded_rect(x, y, mw, mh, 8.0, ink.p.surface);
        c.rounded_rect_outline(x, y, mw, mh, 8.0, 1.0, ink.p.outline_variant.with_alpha(0.6));
        self.push(x, y, mw, mh, Hit::Blank);
        for (i, (label, action)) in menu.items.iter().enumerate() {
            let iy = y + 6.0 + i as f32 * item_h;
            if matches!(action, Action::Header) {
                c.line(x + 12.0, iy + 4.0, x + mw - 12.0, iy + 4.0, 1.0, ink.p.outline_variant.with_alpha(0.6));
                c.text(&ink.f, label, x + 14.0, iy + 21.0, 11.0, Weight::Medium, Align::Start, ink.p.on_surface_variant);
                continue;
            }
            let hit = Hit::MenuItem(i);
            if self.hovered(hit) {
                c.rounded_rect(x + 4.0, iy, mw - 8.0, item_h, 4.0, ink.hover);
            }
            let indent = if matches!(action, Action::AddTo(_) | Action::NewPlaylistWith) { 28.0 } else { 14.0 };
            if matches!(action, Action::NewPlaylistWith) {
                icons::draw(c, Icon::Plus, x + 18.0, iy + item_h / 2.0, 12.0, ink.p.on_surface);
            }
            let label = Canvas::ellipsize(&ink.f, label, 13.0, Weight::Regular, mw - indent - 14.0);
            c.text(&ink.f, &label, x + indent, iy + item_h / 2.0, 13.0, Weight::Regular, Align::Start, ink.p.on_surface);
            self.push(x + 4.0, iy, mw - 8.0, item_h, hit);
        }
    }

    fn render(&self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let (w, h) = (ctx.width, ctx.height);
        let (accent, on_accent) = self.palette.accent_fill();
        let ink = Ink {
            p: self.palette.clone(),
            f: self.fonts.clone(),
            accent,
            on_accent,
            hover: self.palette.secondary_container.with_alpha(0.3),
            selected: self.palette.secondary_container,
            line: self.palette.outline_variant,
        };
        self.hits.borrow_mut().clear();
        self.bars_visible.set(false);
        c.rounded_rect(0.0, 0.0, w, h, 0.0, ink.p.surface);

        let sw = if w < 860.0 { SIDEBAR_COMPACT } else { SIDEBAR_W };
        let (cx, cy, cw, bottom) = (sw, TOP_H, w - sw, h - BAR_H);
        self.content.set((cx, cy, cw, bottom));
        let x0 = cx + PAD;
        let inner = cw - PAD * 2.0;
        let scroll = self.view().scroll;
        let y0 = cy + 8.0 - scroll;
        let height = if !matches!(self.setup, Setup::Ready) {
            self.draw_setup(c, &ink, cx, cy, cw, bottom - cy);
            0.0
        } else {
            match self.page() {
                Page::Home => self.draw_home(c, &ink, x0, y0, inner),
                Page::Search => self.draw_search(c, &ink, x0, y0, inner),
                Page::Remote(..) => self.draw_collection_page(c, &ink, x0, y0, inner),
                Page::Liked | Page::Playlist(_) | Page::Downloads => self.draw_library_page(c, &ink, x0, y0, inner),
                Page::Queue => self.draw_queue(c, &ink, x0, y0, inner),
                Page::Settings => self.draw_settings(c, &ink, x0, y0, inner),
            }
        };
        self.content_h.set(height + 48.0);
        self.draw_scrollbar(c, &ink);

        self.draw_top(c, &ink, cx, cw);
        self.draw_sidebar(c, &ink, sw, h, c.physical_size().0 as f32 / w);
        self.draw_player(c, &ink, w, h);
        self.draw_menu(c, &ink, w, h);

        if let Some((text, _)) = &self.toast {
            let tw = Canvas::text_width(&ink.f, text, 13.0, Weight::Medium) + 40.0;
            let tx = cx + (cw - tw) / 2.0;
            let ty = bottom - 60.0;
            c.shadow(tx, ty, tw, 40.0, 8.0, 8.0, Color { a: 1.0, ..Color::from_u8(0, 0, 0) });
            c.rounded_rect(tx, ty, tw, 40.0, 8.0, ink.p.surface);
            c.rounded_rect_outline(tx, ty, tw, 40.0, 8.0, 1.0, ink.p.outline_variant.with_alpha(0.6));
            c.text(&ink.f, text, tx + tw / 2.0, ty + 20.0, 13.0, Weight::Medium, Align::Center, ink.p.on_surface);
        }
    }
}

enum HeaderArt {
    Url(String, bool),
    Icon(Icon),
    Mosaic(Vec<String>),
}

enum NavIcon {
    Icon(Icon),
    Symbol(Symbol),
}

enum EntryArt {
    Icon(Icon),
    Url(String),
    Letter(String),
}

/// A white text field with an outline: thin grey at rest, accent while typing.
fn draw_field(c: &mut Canvas, ink: &Ink, editor: &Editor, x: f32, y: f32, w: f32, focused: bool) {
    c.rounded_rect(x, y, w, 36.0, 18.0, ink.p.surface);
    if focused {
        c.rounded_rect_outline(x, y, w, 36.0, 18.0, 2.0, ink.p.primary);
    } else {
        c.rounded_rect_outline(x, y, w, 36.0, 18.0, 1.0, ink.line);
    }
    let f = &ink.f;
    let width = |s: &str| Canvas::text_width(f, s, 13.0, Weight::Regular);
    let text = &editor.text;
    let cursor = editor.cursor();
    let available = (w - 32.0).max(1.0);
    let mut start = 0;
    while start < cursor && width(&text[start..cursor]) > available - 2.0 {
        start += text[start..].chars().next().map_or(1, char::len_utf8);
    }
    let mut end = start;
    for (i, ch) in text[start..].char_indices() {
        let next = start + i + ch.len_utf8();
        if width(&text[start..next]) > available {
            break;
        }
        end = next;
    }
    let sel = editor.selection();
    let (a, b) = (sel.start.clamp(start, end), sel.end.clamp(start, end));
    if focused && a < b {
        c.rounded_rect(x + 16.0 + width(&text[start..a]), y + 8.0, width(&text[a..b]), 20.0, 2.0, ink.selected);
    }
    c.text(f, &text[start..end], x + 16.0, y + 18.0, 13.0, Weight::Regular, Align::Start, ink.p.on_surface);
    if focused {
        c.rounded_rect(x + 16.0 + width(&text[start..cursor.clamp(start, end)]), y + 8.0, 1.5, 20.0, 0.0, ink.p.primary);
    }
}

fn tilde(path: &Path) -> String {
    let home = library::home();
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn pick_folder(current: &Path) -> Option<PathBuf> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let request = serde_json::json!({
        "title": "Save downloads to", "accept_label": "Choose", "multiple": false, "directory": true,
        "folder": current.as_os_str().as_bytes(), "filters": [], "filter": 0,
    });
    let output = Command::new("lumen-picker").arg("--request").arg(request.to_string()).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let bytes = value["paths"].as_array()?.first()?.as_array()?;
    let bytes: Vec<u8> = bytes.iter().map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok())).collect::<Option<_>>()?;
    Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

fn open_folder(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    if Command::new("lumen-files").arg(folder).spawn().is_err() {
        let _ = Command::new("xdg-open").arg(folder).spawn();
    }
}

// --------------------------------------------------------------------- app

impl App for Cadence {
    fn app_id(&self) -> &'static str {
        "lumen-cadence"
    }

    fn title(&self) -> String {
        "Cadence".into()
    }

    fn initial_size(&self) -> (u32, u32) {
        (1180, 760)
    }

    fn initial_size_within(&self, bounds: Option<(u32, u32)>, _scale: f32) -> (u32, u32) {
        match bounds {
            Some((bw, bh)) => (1180.min(bw * 9 / 10).max(640), 760.min(bh * 9 / 10).max(480)),
            None => self.initial_size(),
        }
    }

    fn min_size(&self) -> (u32, u32) {
        (600, 480)
    }

    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        let sender = std::sync::Mutex::new(ctx.sender());
        self.tray.start(move |action| {
            let _ = sender.lock().unwrap().send(Box::new(move |app: &mut Cadence, ctx: &mut Ctx<Cadence>| app.tray_action(action, ctx)));
        });
        self.refresh_offline();
        self.start_art_workers(ctx);
        service::prune_art();
        if matches!(self.setup, Setup::Ready) {
            self.service.set_cookies(self.lib.settings.cookies.clone());
            self.load_home(ctx);
            self.cache_library();
            if !self.search.field.text.is_empty() {
                self.stack.push(View { page: Page::Search, scroll: 0.0 });
                self.run_search(true, ctx);
                // Testing hook: play the first song found.
                if std::env::var_os("CADENCE_AUTOPLAY").is_some() {
                    self.autoplay_first(ctx, 0);
                }
            }
        }
        self.tick(ctx);
        ctx.redraw();
    }

    fn close_requested(&mut self, ctx: &mut Ctx<Self>) -> bool {
        // Like Spotify: closing the window leaves the music playing in the tray.
        if self.tray.available() {
            self.save();
            self.menu = None;
            ctx.hide();
            self.sync_tray(true);
            return false;
        }
        self.halt();
        self.save();
        self.service.stop();
        true
    }

    fn resized(&mut self, _ctx: &mut Ctx<Self>) {
        let max = self.max_scroll();
        let view = self.stack.last_mut().unwrap();
        view.scroll = view.scroll.clamp(0.0, max);
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        self.sync_tray(ctx.hidden);
        self.render(c, ctx);
        // Testing hook: `touch $CADENCE_SNAPSHOT.req` saves the next frame as a PNG.
        if let Some(path) = std::env::var_os("CADENCE_SNAPSHOT") {
            let request = PathBuf::from(format!("{}.req", path.to_string_lossy()));
            if request.exists() {
                let _ = std::fs::remove_file(&request);
                let _ = c.pixmap.save_png(&path);
            }
        }
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        let m = ctx.modifiers;
        let raw = e.keysym.raw();
        // Media keys work whatever has focus.
        match raw {
            0x1008ff14 | 0x1008ff31 => return self.after_key(|a, ctx| a.toggle(ctx), ctx), // Play, Pause
            0x1008ff17 => return self.after_key(|a, ctx| a.step(1, ctx), ctx),             // Next
            0x1008ff16 => return self.after_key(|a, ctx| a.step(-1, ctx), ctx),            // Prev
            _ => {}
        }
        if self.menu.is_some() {
            if e.keysym == Keysym::Escape {
                self.menu = None;
            }
            ctx.redraw();
            return;
        }
        if let Some(editor) = &mut self.renaming {
            match e.keysym {
                Keysym::Return | Keysym::KP_Enter => self.commit_rename(),
                Keysym::Escape => self.renaming = None,
                Keysym::v | Keysym::V if m.ctrl => ctx.request_paste(),
                key => {
                    editor.key(key, m.ctrl, m.shift);
                    if !m.ctrl && let Some(text) = e.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) {
                        editor.insert(text);
                    }
                }
            }
            ctx.redraw();
            return;
        }
        let typing = self.search.focused && *self.page() == Page::Search;
        if typing {
            match e.keysym {
                Keysym::Return | Keysym::KP_Enter => self.run_search(true, ctx),
                Keysym::Escape => self.search.focused = false,
                Keysym::Down | Keysym::Tab => self.search.focused = false,
                Keysym::v | Keysym::V if m.ctrl => ctx.request_paste(),
                Keysym::c | Keysym::C if m.ctrl => {
                    let text = self.search.field.selected_text().to_string();
                    if !text.is_empty() {
                        ctx.copy_text(text);
                    }
                }
                key => {
                    let before = self.search.field.text.clone();
                    self.search.field.key(key, m.ctrl, m.shift);
                    if !m.ctrl
                        && !m.alt
                        && let Some(text) = e.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
                    {
                        self.search.field.insert(text);
                    }
                    if self.search.field.text != before {
                        self.edited(ctx);
                    }
                }
            }
            ctx.redraw();
            return;
        }
        match e.keysym {
            Keysym::space => self.toggle(ctx),
            Keysym::f | Keysym::F | Keysym::l | Keysym::L if m.ctrl => {
                self.go(Page::Search, ctx);
                self.search.focused = true;
            }
            Keysym::slash => {
                self.go(Page::Search, ctx);
                self.search.focused = true;
            }
            Keysym::Right if m.ctrl => self.step(1, ctx),
            Keysym::Left if m.ctrl => self.step(-1, ctx),
            Keysym::Left if m.alt => self.back(),
            Keysym::BackSpace => self.back(),
            Keysym::Right => {
                let t = self.position() + 5.0;
                self.seek(t, ctx);
            }
            Keysym::Left => {
                let t = self.position() - 5.0;
                self.seek(t, ctx);
            }
            Keysym::Up => self.set_volume(self.level() + 0.05),
            Keysym::Down => self.set_volume(self.level() - 0.05),
            Keysym::s | Keysym::S if m.ctrl => self.toggle_shuffle(),
            Keysym::r | Keysym::R if m.ctrl => self.activate(Hit::Repeat, ctx),
            Keysym::m => self.toggle_mute(),
            _ => return,
        }
        ctx.redraw();
    }

    fn paste(&mut self, text: String, ctx: &mut Ctx<Self>) {
        let line = text.lines().next().unwrap_or("").trim().to_string();
        if let Some(editor) = &mut self.renaming {
            editor.insert(&line);
        } else if *self.page() == Page::Search {
            self.search.field.insert(&line);
            self.edited(ctx);
        }
        ctx.redraw();
    }

    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        match event {
            Pointer::Motion { x, y } => {
                self.mouse = (x, y);
                if self.scrubbing.is_some() {
                    let (sx, sw) = self.seek_track.get();
                    self.scrubbing = Some(((x - sx) / sw).clamp(0.0, 1.0) as f64 * self.duration);
                    ctx.redraw();
                }
                if self.dragging_volume {
                    let (vx, vw) = self.volume_track.get();
                    self.set_volume((x - vx) / vw);
                    ctx.redraw();
                }
                if let (Some((y0, scroll0)), Some((_, thumb_h, view, max))) = (self.dragging_thumb, self.thumb.get()) {
                    let per_px = max / (view - 8.0 - thumb_h).max(1.0);
                    self.stack.last_mut().unwrap().scroll = (scroll0 + (y - y0) * per_px).clamp(0.0, max);
                    ctx.redraw();
                    return;
                }
                let hover = self.hit_at(x, y);
                if hover != self.hover {
                    self.hover = hover;
                    // Get a song ready while the pointer rests on it.
                    if let Some(Hit::Row(list, i) | Hit::SongCard(list, i)) = hover
                        && let Some(id) = self.tracks(list).get(i).map(|t| t.id.clone())
                    {
                        self.prefetch(vec![id]);
                    }
                    if let Some(hit) = hover {
                        self.preload(hit, ctx);
                    }
                    ctx.redraw();
                }
            }
            Pointer::Press { x, y, button } => {
                self.mouse = (x, y);
                let hit = self.hit_at(x, y);
                if button == BTN_LEFT {
                    if let Some(hit) = hit {
                        self.activate(hit, ctx);
                    } else {
                        self.search.focused = false;
                    }
                } else if button == BTN_RIGHT {
                    match hit {
                        Some(
                            Hit::Row(list, i)
                            | Hit::RowLike(list, i)
                            | Hit::RowMore(list, i)
                            | Hit::RowArtist(list, i)
                            | Hit::RowAlbum(list, i)
                            | Hit::SongCard(list, i),
                        ) => self.open_menu(list, i, x, y),
                        _ => self.menu = None,
                    }
                }
                self.hover = self.hit_at(x, y);
                ctx.redraw();
            }
            Pointer::Release { .. } => {
                self.dragging_thumb = None;
                if let Some(t) = self.scrubbing.take() {
                    self.seek(t, ctx);
                }
                if self.dragging_volume {
                    self.dragging_volume = false;
                    self.save();
                }
                ctx.redraw();
            }
            Pointer::Scroll { x, y, dy, discrete, .. } => {
                // A wheel notch arrives as 15 (times Lumen's scroll speed); make it ~110 px.
                let steps = if discrete != 0 { dy * 110.0 / 15.0 } else { dy * 1.5 };
                let (cx, cy, _, bottom) = self.content.get();
                if self.menu.is_some() {
                    return;
                }
                if x >= cx && y >= cy && y < bottom {
                    let max = self.max_scroll();
                    let view = self.stack.last_mut().unwrap();
                    view.scroll = (view.scroll + steps).clamp(0.0, max);
                    self.hover = None;
                } else if y >= bottom {
                    self.set_volume(self.level() - steps / 600.0);
                }
                ctx.redraw();
            }
            Pointer::Leave => {
                self.hover = None;
                ctx.redraw();
            }
        }
    }
}

impl Cadence {
    /// Tells the tray menu what is playing.
    fn sync_tray(&self, hidden: bool) {
        let current = self.current();
        self.tray.update(tray::Status {
            hidden,
            playing: self.playing,
            has_track: current.is_some(),
            now_playing: current.map(|t| if t.artists.is_empty() { t.title.clone() } else { format!("{} · {}", t.title, t.artists) }).unwrap_or_default(),
        });
    }

    fn tray_action(&mut self, action: tray::Action, ctx: &mut Ctx<Self>) {
        use tray::Action;
        let mut hidden = ctx.hidden;
        match action {
            Action::Toggle if ctx.hidden => { ctx.show(); hidden = false; }
            Action::Toggle => { self.menu = None; ctx.hide(); hidden = true; }
            Action::Show => { ctx.show(); hidden = false; }
            Action::PlayPause => self.toggle(ctx),
            Action::Next => self.step(1, ctx),
            Action::Previous => self.step(-1, ctx),
            Action::Quit => {
                self.halt();
                self.save();
                self.service.stop();
                ctx.close();
                return;
            }
        }
        self.tick(ctx);
        self.sync_tray(hidden);
        ctx.redraw();
    }

    fn after_key(&mut self, f: impl FnOnce(&mut Self, &mut Ctx<Self>), ctx: &mut Ctx<Self>) {
        f(self, ctx);
        ctx.redraw();
    }

    /// Testing hook: once search results arrive, play the first song.
    fn autoplay_first(&mut self, ctx: &mut Ctx<Self>, tries: u32) {
        if !self.search.results.songs.is_empty() {
            self.play_list(List::Search, 0, ctx);
            return;
        }
        if tries < 100 {
            ctx.after(Duration::from_millis(100), move |app: &mut Cadence, ctx| app.autoplay_first(ctx, tries + 1));
        }
    }
}

fn main() {
    // Already running (perhaps in the tray): that window comes up instead.
    let Some(tray) = tray::claim() else { return };
    let lib = Library::load();
    let volume = Arc::new(AtomicU32::new((lib.settings.volume * 1000.0) as u32));
    let query = std::env::args().nth(1).unwrap_or_default();
    let setup = if service::installed() { Setup::Ready } else { Setup::Missing };
    let service = Service::new();
    if matches!(setup, Setup::Ready) {
        service.warm_up();
    }
    let home = std::fs::read_to_string(home_cache()).ok().and_then(|s| serde_json::from_str::<Vec<Section>>(&s).ok()).map(Ok);
    lumen_app::run(Cadence {
        tray,
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        service,
        downloaded: HashSet::new(),
        offline: Vec::new(),
        setup,
        stack: vec![View { page: Page::Home, scroll: 0.0 }],
        search: Search {
            field: Editor::at_end(query),
            focused: false,
            scope: 0,
            typed: 0,
            sent: 0,
            query: String::new(),
            status: Status::Idle,
            results: Results::default(),
            cache: HashMap::new(),
        },
        home,
        home_loading: false,
        remote: HashMap::new(),
        greeting: greeting(),
        queue: Vec::new(),
        pos: 0,
        unshuffled: None,
        shuffle: false,
        repeat: Repeat::Off,
        playing: false,
        loading: false,
        playback: None,
        source: None,
        generation: 0,
        base: 0.0,
        clock: None,
        duration: 0.0,
        retried: false,
        radio_seed: String::new(),
        volume,
        muted: false,
        prefetched: HashSet::new(),
        cache_asked: HashSet::new(),
        downloads: HashMap::new(),
        art: RefCell::new(HashMap::new()),
        art_queue: Arc::new(ArtQueue::default()),
        hits: RefCell::new(Vec::new()),
        content: Cell::new((0.0, 0.0, 0.0, 0.0)),
        content_h: Cell::new(0.0),
        seek_track: Cell::new((0.0, 1.0)),
        volume_track: Cell::new((0.0, 1.0)),
        hover: None,
        mouse: (0.0, 0.0),
        menu: None,
        renaming: None,
        scrubbing: None,
        dragging_volume: false,
        toast: None,
        ticking: false,
        phase: 0.0,
        started_at: Instant::now(),
        bars_visible: Cell::new(false),
        thumb: Cell::new(None),
        dragging_thumb: None,
        browsers: service::browsers(),
        lib,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_counts_read_naturally() {
        assert_eq!(fmt_time(65.4), "1:05");
        assert_eq!(fmt_time(3725.0), "1:02:05");
        assert_eq!(songs(1), "1 song");
        let t = |d| Track { duration: d, ..Default::default() };
        assert_eq!(total_time(&[t(1800), t(1800), t(300)]), "1 hr 5 min");
    }

    #[test]
    fn cards_fill_the_row() {
        let (cols, w) = Cadence::card_columns(800.0);
        assert!(cols >= 4);
        assert!((cols as f32 * w + GAP * (cols - 1) as f32 - 800.0).abs() < 0.01);
        assert_eq!(Cadence::card_columns(100.0).0, 1);
    }

    #[test]
    fn service_answers_parse() {
        let c: Collection = serde_json::from_str(r#"{"kind":"album","title":"X","tracks":[{"id":"a","duration":10}]}"#).unwrap();
        assert_eq!(c.tracks[0].duration, 10);
        let r: Results = serde_json::from_str(r#"{"songs":[]}"#).unwrap();
        assert!(r.artists.is_empty());
    }
}
