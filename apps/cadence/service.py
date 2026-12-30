"""Cadence's YouTube Music service.

A long-running helper that the Cadence app talks to over stdin/stdout, one
JSON object per line. Requests look like {"id": 3, "op": "search", ...};
replies are {"id": 3, "ok": true, "data": ...} or {"id": 3, "ok": false,
"error": "..."}. Downloads also send {"id": 3, "progress": 0.42}.

Keeping one process alive means Python, ytmusicapi and yt-dlp are imported
once, the HTTP sessions stay warm, and resolved stream URLs are cached, so
pressing play on a prefetched song starts almost immediately.
"""

import json
import os
import re
import subprocess
import sys
import threading
import time
import traceback
import urllib.request
from concurrent.futures import ThreadPoolExecutor

import requests
from requests.adapters import HTTPAdapter
from ytmusicapi import YTMusic
import yt_dlp

OUT_LOCK = threading.Lock()
yt = YTMusic()

# Requests the user is waiting for, and background prefetching, use separate
# pools so a burst of prefetches never delays a click.
FRONT = ThreadPoolExecutor(8)
BACK = ThreadPoolExecutor(4)
# Work that a FRONT request waits on runs here, so FRONT can never deadlock.
INNER = ThreadPoolExecutor(8)
# Cover downloads: one keep-alive session, so a screenful of covers reuses a
# few TLS connections instead of opening one each.
ART = ThreadPoolExecutor(12)
ART_SESSION = requests.Session()
ART_SESSION.mount("https://", HTTPAdapter(pool_connections=4, pool_maxsize=12))


# Replies get stdout to themselves. Anything else that prints there (yt-dlp's
# progress bar, ffmpeg) would corrupt a reply line, so it goes to stderr.
OUT = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)
sys.stdout = sys.stderr


def send(obj):
    line = json.dumps(obj, ensure_ascii=False)
    with OUT_LOCK:
        OUT.write(line + "\n")
        OUT.flush()


# ---------------------------------------------------------------- metadata


def thumb(thumbnails, size=320):
    """The best thumbnail URL, asking Google's image servers for `size` px."""
    if not thumbnails:
        return ""
    url = max(thumbnails, key=lambda t: t.get("width") or 0).get("url", "")
    if "googleusercontent.com" in url or "ggpht.com" in url:
        url = re.sub(r"=(w\d+-h\d+|s\d+)[^/]*$", f"=w{size}-h{size}-l90-rj", url)
    return url


def seconds(text):
    if not text:
        return 0
    total = 0
    for part in str(text).split(":"):
        if not part.isdigit():
            return 0
        total = total * 60 + int(part)
    return total


def artists_of(item):
    names, first_id = [], ""
    for artist in item.get("artists") or []:
        name = artist.get("name") or ""
        # ytmusicapi sometimes reports the result type as an artist.
        if not name or name in ("Song", "Video") and not artist.get("id"):
            continue
        names.append(name)
        if not first_id and artist.get("id"):
            first_id = artist["id"]
    return ", ".join(names), first_id


def track(item, album=None, art=""):
    """A song as the app sees it. A music video or fan upload comes back as
    its official album song once that's known (see song_for)."""
    artists, artist_id = artists_of(item)
    video, kind = item.get("videoId") or "", item.get("videoType")
    if video:
        with SONG_LOCK:
            KNOWN.setdefault(video, {"type": kind, "title": item.get("title") or "", "artists": artists})
            known = SONG_OF.get(video)
        if known and known.get("title") and known["id"] != video:
            return dict(known)
    alb = item.get("album")
    album_name = album_id = ""
    if isinstance(alb, dict):
        album_name, album_id = alb.get("name") or "", alb.get("id") or ""
    elif isinstance(alb, str):
        album_name = alb
    if album:
        album_name = album_name or album.get("title", "")
        album_id = album_id or album.get("id", "")
    duration = item.get("duration_seconds") or seconds(item.get("duration") or item.get("length"))
    return {
        "id": item.get("videoId") or "",
        "title": item.get("title") or "",
        "artists": artists,
        "artist_id": artist_id,
        "album": album_name,
        "album_id": album_id,
        "duration": int(duration or 0),
        "art": thumb(item.get("thumbnails") or item.get("thumbnail")) or art,
    }


def tracks(items, album=None, art=""):
    out = [t for t in (track(i, album, art) for i in items or []) if t["id"]]
    # Find the songs behind any videos now, so they're ready when clicked.
    for i in items or []:
        video = i.get("videoId")
        if video and i.get("videoType") and not is_song(i["videoType"]):
            with SONG_LOCK:
                todo = video not in SONG_OF and video not in MAPPING
                if todo:
                    MAPPING[video] = MAP.submit(find_song, video)
    return out


# ----------------------------------------------------------- official songs
# YouTube Music mixes music videos and fan uploads into radios, the home feed
# and playlists. Cadence plays only songs: a video is swapped for the same
# song from the artist's official release. A music video without one still
# plays (it's from the official channel); a fan upload without one doesn't.

SONGS_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "songs.json")
SONG_LOCK = threading.Lock()
KNOWN = {}    # video id -> {"type", "title", "artists"} seen in lists this run
MAPPING = {}  # video id -> Future of find_song
MAP = ThreadPoolExecutor(4)
try:
    with open(SONGS_PATH) as f:
        SONG_OF = json.load(f)  # video id -> the track to play instead, or None
    FIRST_RUN = False
except (OSError, ValueError):
    SONG_OF, FIRST_RUN = {}, True
SONG_TYPES = ("MUSIC_VIDEO_TYPE_ATV", "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_MUSIC")
NOISE = re.compile(r"\s*[\(\[][^\)\]]*\b(official|video|lyrics?|audio|visuali[sz]er|hd|hq|4k|mv|clip|explicit|uncensored)\b[^\)\]]*[\)\]]", re.I)
FEAT = re.compile(r"\s+[\(\[]?(ft\.?|feat\.?|featuring)\s.*$", re.I)


def is_song(kind):
    return kind is None or kind in SONG_TYPES


def norm(text):
    import unicodedata
    text = unicodedata.normalize("NFKD", text or "").lower().replace("$", "s").replace("&", "and")
    return "".join(c for c in text if c.isalnum())


def channel(name):
    """An artist's name without a channel's dressing ("ArtistVEVO", "Artist - Topic")."""
    return re.sub(r"(vevo|\s*-\s*topic|\s+official)$", "", (name or "").strip(), flags=re.I)


def save_songs():
    with SONG_LOCK:
        data = json.dumps(SONG_OF)
    part = SONGS_PATH + ".part"
    try:
        with open(part, "w") as f:
            f.write(data)
        os.replace(part, SONGS_PATH)
    except OSError:
        pass


def match_song(info):
    """The official song a video is of, or None."""
    title = NOISE.sub("", info["title"]).strip()
    artists = [norm(channel(a)) for a in (info["artists"] or "").split(",") if norm(channel(a))]
    if " - " in title:
        left, right = (s.strip() for s in title.split(" - ", 1))
        # "Artist - Song" uploads; a fan's channel name says nothing.
        if not artists or any(a in norm(left) or norm(left) in a for a in artists) or info["type"] != "MUSIC_VIDEO_TYPE_OMV":
            artists = [norm(a) for a in re.split(r",|&| x | and ", left) if norm(a)]
            title = right
    title = FEAT.sub("", NOISE.sub("", title)).strip(" -\"'")
    want = norm(title)
    if not want:
        return None
    query = f"{title} {(info['artists'] or '').split(',')[0]}" if info["type"] == "MUSIC_VIDEO_TYPE_OMV" else f"{title} {' '.join(artists)}"
    for r in yt.search(query, filter="songs", limit=10):
        got = norm(FEAT.sub("", NOISE.sub("", r.get("title") or "")))
        if not got or not (got == want or min(len(got), len(want)) >= 4 and (got.startswith(want) or want.startswith(got))):
            continue
        names = [norm(a.get("name")) for a in r.get("artists") or [] if norm(a.get("name"))]
        if artists and not any(a in n or n in a for a in artists for n in names):
            continue
        if r.get("videoId") and is_song(r.get("videoType")):
            return r
    return None


def find_song(video):
    """Works out what to play for `video`: {"id": video} when it's already a
    song, the official song's track when it's a video, None when there's no
    official version."""
    try:
        with SONG_LOCK:
            info = KNOWN.get(video)
        if info is None:
            first = (yt.get_watch_playlist(video, limit=1).get("tracks") or [{}])[0]
            info = {"type": first.get("videoType"), "title": first.get("title") or "", "artists": artists_of(first)[0]}
            with SONG_LOCK:
                KNOWN[video] = info
        if is_song(info["type"]):
            result = {"id": video}
        else:
            found = match_song(info)
            if found:
                result = track(found)
            elif info["type"] == "MUSIC_VIDEO_TYPE_OMV":
                result = {"id": video}
            else:
                result = None
        with SONG_LOCK:
            SONG_OF[video] = result
        save_songs()
        if result is None or result["id"] != video:
            # Any audio saved for it was the video's.
            stale = cached_audio(video)
            if stale:
                try:
                    os.remove(stale)
                except OSError:
                    pass
        return result
    except Exception as error:
        print(f"cadence: finding the song for {video} failed: {error}", file=sys.stderr)
        return {"id": video}  # don't block playback over it; ask again next run
    finally:
        with SONG_LOCK:
            MAPPING.pop(video, None)


def decided(video):
    """(True, song) when what to play for `video` is already known."""
    with SONG_LOCK:
        if video in SONG_OF:
            return True, SONG_OF[video]
        info = KNOWN.get(video)
    if info is not None and is_song(info["type"]):
        return True, {"id": video}
    return False, None


def song_for(video):
    done, song = decided(video)
    if done:
        return song
    with SONG_LOCK:
        future = MAPPING.get(video)
        # Someone is already working it out inline (True), or a background
        # job is: wait for that one, unless it hasn't started yet.
        if future is None or future is not True and not future.running() and future.cancel():
            future = None
            MAPPING[video] = True  # claimed: a list's background mapping won't start another
    if future is None or future is True:
        return find_song(video)
    return future.result()


NO_SONG = "There's no official version of this song on YouTube Music"


def card(item, kind=None):
    """An album, artist or playlist tile."""
    kind = kind or item.get("resultType") or ""
    if kind == "artist":
        name = item.get("artist") or item.get("title") or ""
        return {"kind": "artist", "id": item.get("browseId") or "", "title": name,
                "subtitle": "Artist", "art": thumb(item.get("thumbnails"))}
    if kind in ("album", "single", "ep"):
        artists, _ = artists_of(item)
        sub = " · ".join(x for x in [item.get("type") or "Album", item.get("year") or "", artists] if x)
        return {"kind": "album", "id": item.get("browseId") or "", "title": item.get("title") or "",
                "subtitle": sub, "art": thumb(item.get("thumbnails"))}
    pid = item.get("playlistId") or item.get("browseId") or ""
    author = item.get("author")
    if isinstance(author, list):
        author = ", ".join(a.get("name", "") for a in author)
    sub = author or item.get("description") or "Playlist"
    return {"kind": "playlist", "id": pid, "title": item.get("title") or "",
            "subtitle": str(sub), "art": thumb(item.get("thumbnails"))}


# ------------------------------------------------------------------ browse


def op_search(req):
    query = req["q"]
    scope = req.get("scope", "all")
    if scope == "songs":
        return {"songs": tracks(yt.search(query, filter="songs", limit=40))}
    kinds = {"albums": "album", "artists": "artist", "playlists": "playlist"}
    if scope in kinds:
        return {scope: [card(i, kinds[scope]) for i in yt.search(query, filter=scope, limit=40)]}
    # Everything at once: four quick filtered searches in parallel beat one
    # slow unfiltered one, and give cleaner data.
    jobs = {
        "songs": INNER.submit(lambda: tracks(yt.search(query, filter="songs", limit=20))),
        "artists": INNER.submit(lambda: [card(i, "artist") for i in yt.search(query, filter="artists", limit=10)]),
        "albums": INNER.submit(lambda: [card(i, "album") for i in yt.search(query, filter="albums", limit=20)]),
        "playlists": INNER.submit(lambda: [card(i, "playlist") for i in yt.search(query, filter="playlists", limit=20)]),
    }
    out = {}
    for key, job in jobs.items():
        try:
            out[key] = job.result()
        except Exception:
            out[key] = []
    return out


def op_suggest(req):
    return yt.get_search_suggestions(req["q"])[:8]


def op_home(req):
    sections = []
    for section in yt.get_home(limit=req.get("limit", 8)):
        songs, cards = [], []
        for item in section.get("contents") or []:
            if not item:
                continue
            if item.get("podcastId") or item.get("videoType") == "MUSIC_VIDEO_TYPE_PODCAST_EPISODE":
                continue
            if item.get("videoId"):
                songs.append(track(item))
            elif item.get("browseId", "").startswith("MPRE") or item.get("year") is not None and item.get("browseId"):
                cards.append(card(item, "album"))
            elif item.get("subscribers") is not None or item.get("browseId", "").startswith("UC"):
                cards.append(card(item, "artist"))
            elif item.get("playlistId") or item.get("browseId"):
                cards.append(card(item, "playlist"))
        if songs or cards:
            sections.append({"title": section.get("title") or "", "songs": songs, "cards": cards})
    return sections


def op_album(req):
    a = yt.get_album(req["browse"])
    art = thumb(a.get("thumbnails"), 544)
    info = {"title": a.get("title", ""), "id": req["browse"]}
    artists, artist_id = artists_of(a)
    return {
        "kind": "album", "id": req["browse"], "title": a.get("title", ""),
        "subtitle": " · ".join(x for x in [a.get("type") or "Album", artists, a.get("year") or ""] if x),
        "artist_id": artist_id, "art": art,
        "tracks": tracks(a.get("tracks"), info, thumb(a.get("thumbnails"))),
    }


def op_playlist(req):
    limit = req.get("limit", 300)
    p = yt.get_playlist(req["browse"], limit=limit)
    author = p.get("author")
    if isinstance(author, dict):
        author = author.get("name")
    elif isinstance(author, list):
        author = ", ".join(x.get("name", "") for x in author)
    return {
        "kind": "playlist", "id": req["browse"], "title": p.get("title", ""),
        "subtitle": " · ".join(x for x in [author or "Playlist", f"{p.get('trackCount') or len(p.get('tracks') or [])} songs"] if x),
        "art": thumb(p.get("thumbnails"), 544),
        "tracks": tracks(p.get("tracks")),
        # The first page came back quickly; the app asks for the rest after.
        "more": limit < 300 and (p.get("trackCount") or 0) > len(p.get("tracks") or []),
    }


def op_artist(req):
    a = yt.get_artist(req["browse"])
    songs = (a.get("songs") or {}).get("results") or []
    section = lambda key, kind: [card(i, kind) for i in ((a.get(key) or {}).get("results") or [])]
    sub = a.get("monthlyListeners") or a.get("subscribers") or ""
    return {
        "kind": "artist", "id": req["browse"], "title": a.get("name", ""),
        "subtitle": f"{sub} monthly listeners" if a.get("monthlyListeners") else (f"{sub} subscribers" if sub else "Artist"),
        "art": thumb(a.get("thumbnails"), 544),
        "tracks": tracks(songs),
        "all_songs": (a.get("songs") or {}).get("browseId") or "",
        "albums": section("albums", "album"),
        "singles": section("singles", "album"),
        "related": section("related", "artist"),
    }


def op_art(req):
    """Downloads a cover to `path` for the app to decode."""
    r = ART_SESSION.get(req["url"], timeout=15)
    r.raise_for_status()
    part = req["path"] + ".part"
    with open(part, "wb") as f:
        f.write(r.content)
    os.replace(part, req["path"])
    return True


def op_radio(req):
    w = yt.get_watch_playlist(req["video"], radio=True, limit=req.get("limit", 30))
    return tracks(w.get("tracks"))


# ----------------------------------------------------------------- streams

STREAMS = {}  # video id -> (url, expires, headers)
PENDING = {}  # video id -> Future
STREAM_LOCK = threading.RLock()  # re-entered when Newest drops a job
YDL_OPTS = {
    "quiet": True,
    "no_warnings": True,
    "noprogress": True,
    "format": "bestaudio/best",
    "skip_download": True,
    "noplaylist": True,
    "cachedir": os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "lumen-cadence/yt-dlp"),
}
COOKIES = None  # a --cookies-from-browser spec, set by the app
# After YouTube has asked for a sign-in, go straight to the signed-in way for a while.
SIGNED_UNTIL = 0.0


def deno():
    here = os.path.join(os.path.dirname(sys.executable), "deno")
    for path in [here, os.path.expanduser("~/.deno/bin/deno"), "/usr/bin/deno"]:
        if os.access(path, os.X_OK):
            return path
    return None


def ydl_opts(extra=None, signed=False):
    """Fast by default: no cookies and no JavaScript challenge solving, which
    YouTube still serves audio for and takes ~1.5 s. The signed-in way borrows a
    browser's cookies and solves YouTube's challenges with Deno (~3-4 s)."""
    opts = dict(YDL_OPTS)
    if signed:
        if COOKIES:
            browser, _, profile = COOKIES.partition(":")
            opts["cookiesfrombrowser"] = (browser, profile or None, None, None)
        runtime = deno()
        if runtime:
            opts["js_runtimes"] = {"deno": {"path": runtime}}
    opts.update(extra or {})
    return opts


def can_sign_in():
    return bool(COOKIES) or deno() is not None


def needs_sign_in(error):
    text = str(error)
    return any(k in text for k in ("Sign in", "not a bot", "format is not available", "HTTP Error 403", "unavailable"))


def with_fallback(run):
    """Runs `run(signed)` the fast way, falling back to the signed-in way."""
    global SIGNED_UNTIL
    if time.time() < SIGNED_UNTIL and can_sign_in():
        return run(True)
    try:
        return run(False)
    except Exception as error:
        if not (needs_sign_in(error) and can_sign_in()):
            raise
        result = run(True)
        if "Sign in" in str(error) or "bot" in str(error):
            SIGNED_UNTIL = time.time() + 600
        return result


_local = threading.local()


def ydl(signed):
    """One YoutubeDL per thread and kind: they're not thread-safe, but reusable."""
    key = (signed, COOKIES if signed else None)
    cache = getattr(_local, "ydls", None)
    if cache is None:
        cache = _local.ydls = {}
    if key not in cache:
        cache[key] = yt_dlp.YoutubeDL(ydl_opts(signed=signed))
    return cache[key]


def resolve(video):
    url_of = "https://www.youtube.com/watch?v=" + video
    info = with_fallback(lambda signed: ydl(signed).extract_info(url_of, download=False))
    url = info["url"]
    match = re.search(r"[?&]expire=(\d+)", url)
    expires = int(match.group(1)) if match else time.time() + 3 * 3600
    # YouTube refuses a fresh URL (403) until `available_at`; yt-dlp's own
    # downloader sleeps for it, so we must too before handing it to ffmpeg.
    available = info.get("available_at") or max(
        [f.get("available_at") or 0 for f in info.get("requested_formats") or []] or [0])
    result = {"url": url, "expires": expires, "headers": info.get("http_headers") or {},
              "duration": info.get("duration") or 0, "available_at": available}
    with STREAM_LOCK:
        STREAMS[video] = result
    return result


def stream(video, pool):
    """A playable URL for `video`, cached, sharing any lookup already running."""
    with STREAM_LOCK:
        cached = STREAMS.get(video)
        if cached and cached["expires"] - time.time() > 600:
            return None, cached
        future = PENDING.get(video)
        if future is None:
            future = pool.submit(resolve, video)
            PENDING[video] = future
            future.add_done_callback(lambda _f, v=video: PENDING.pop(v, None))
    return future, None


QUICK_CLIENT = {"youtube": {"player_client": ["tv_simply"]}}


def quick(video):
    """A URL YouTube serves at once, from its TV client: a 360p MP4 whose AAC
    audio is a little below the Opus stream's, but it needs no waiting. The
    normal lookup's URL is refused for 4-15 s after it's made."""
    key = "quick"
    cache = getattr(_local, "ydls", None)
    if cache is None:
        cache = _local.ydls = {}
    if key not in cache:
        cache[key] = yt_dlp.YoutubeDL(ydl_opts({"extractor_args": QUICK_CLIENT}))
    info = cache[key].extract_info("https://www.youtube.com/watch?v=" + video, download=False)
    url = info["url"]
    match = re.search(r"[?&]expire=(\d+)", url)
    expires = int(match.group(1)) if match else time.time() + 3 * 3600
    return {"url": url, "expires": expires, "headers": info.get("http_headers") or {},
            "duration": info.get("duration") or 0, "available_at": 0}


def playable(result):
    """Whether YouTube already serves `result`'s URL (it answers 403 until then)."""
    request = urllib.request.Request(result["url"], headers={**result.get("headers", {}), "Range": "bytes=0-1023"})
    try:
        with urllib.request.urlopen(request, timeout=6) as reply:
            return reply.status in (200, 206)
    except Exception:
        return False


def ready(result):
    return (result.get("available_at") or 0) + 0.3 <= time.time()


QUICK = {}      # video id -> a quick result already known to play
QUICK_FUT = {}  # video id -> Future of a quick lookup in flight


class Newest:
    """A small pool that runs the most recent request first and forgets old
    ones: what's on screen (or under the pointer) now matters more than a
    page left a minute ago, and it bounds how hard YouTube gets asked."""

    def __init__(self, workers, keep):
        import collections
        self.jobs, self.keep = collections.deque(), keep
        self.ready = threading.Condition()
        for _ in range(workers):
            threading.Thread(target=self.work, daemon=True).start()

    def submit(self, fn, *args):
        from concurrent.futures import Future
        future = Future()
        with self.ready:
            self.jobs.append((future, fn, args))
            while len(self.jobs) > self.keep:
                old, _, old_args = self.jobs.popleft()
                old.cancel()
                with STREAM_LOCK:
                    if QUICK_FUT.get(old_args[0]) is old:
                        QUICK_FUT.pop(old_args[0], None)
            self.ready.notify()
        return future

    def work(self):
        while True:
            with self.ready:
                while not self.jobs:
                    self.ready.wait()
                future, fn, args = self.jobs.pop()
            if not future.set_running_or_notify_cancel():
                continue
            try:
                future.set_result(fn(*args))
            except BaseException as error:
                future.set_exception(error)


QUICK_POOL = Newest(4, keep=16)


def quick_lookup(video, probe):
    try:
        result = quick(video)
        if probe and not playable(result):
            return None
        with STREAM_LOCK:
            QUICK[video] = result
        return result
    finally:
        with STREAM_LOCK:
            QUICK_FUT.pop(video, None)


def quick_future(video, pool, probe):
    """A quick lookup for `video`, joining one already running (a hovered
    song's prefetch) rather than starting over."""
    with STREAM_LOCK:
        future = QUICK_FUT.get(video)
        if future is not None and not future.cancelled() and (future.running() or future.done() or not future.cancel()):
            return future
        future = pool.submit(quick_lookup, video, probe)
        QUICK_FUT[video] = future
        return future


def play_url(video, fresh):
    if fresh:
        with STREAM_LOCK:
            STREAMS.pop(video, None)
            QUICK.pop(video, None)
    with STREAM_LOCK:
        cached = STREAMS.get(video)
        known = QUICK.get(video)
    # A prefetched song whose wait is over plays the best audio straight away.
    if cached and cached["expires"] - time.time() > 600 and ready(cached):
        return cached
    # A quick URL found ahead of time also plays straight away.
    if known and known["expires"] - time.time() > 600:
        return known
    # Otherwise race the quick lookup (~2 s, plays at once) against the normal
    # one (its URL is refused for 4-15 s), and take the first that plays.
    fast = quick_future(video, INNER, probe=False)
    future, cached = stream(video, INNER)
    deadline, error = time.time() + 40, None
    while time.time() < deadline:
        if cached is None and future is not None and future.done():
            error = future.exception()
            cached = None if error else future.result()
            future = None
        if cached and ready(cached) and (playable(cached) or time.time() > cached["available_at"] + 8):
            return cached
        if fast is not None and fast.done():
            try:
                result = fast.result()
            except Exception:
                result = None
            fast = None
            if result:
                return result
        if future is None and cached is None and fast is None:
            break
        time.sleep(0.03)
    if cached:
        return cached
    # Both failed: report the normal lookup's error, which is the useful one.
    raise error or RuntimeError("YouTube didn't serve this song in time")


def op_stream(req):
    video, fresh = req["video"], req.get("fresh")
    done, song = decided(video)
    early = None
    if not done:
        # Most songs are songs: look the stream up while checking.
        early = INNER.submit(play_url, video, fresh)
        song = song_for(video)
    if song is None:
        raise RuntimeError(NO_SONG)
    if song["id"] == video:
        return early.result() if early else play_url(video, fresh)
    result = dict(play_url(song["id"], fresh))
    result["song"] = song
    return result


def prefetch_one(video):
    try:
        song = song_for(video)
        if song is not None:
            quick_future(song["id"], QUICK_POOL, probe=True)
    except Exception:
        pass


def op_prefetch(req):
    # Newest runs first, so submit the top of the list last.
    for video in reversed(req.get("videos") or []):
        with STREAM_LOCK:
            known = QUICK.get(video)
            if known and known["expires"] - time.time() > 600 or video in QUICK_FUT:
                continue
        done, song = decided(video)
        if done:
            if song is not None:
                quick_future(song["id"], QUICK_POOL, probe=True)
        else:
            BACK.submit(prefetch_one, video)
    op_intro({"videos": req.get("videos") or []})
    return True


# ------------------------------------------------------------- audio cache

AUDIO_DIR = os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "lumen-cadence/audio")
AUDIO_BUDGET = 4 * 1024 ** 3
AUDIO_EXTS = ("webm", "m4a", "opus", "mp4", "mp3", "ogg")
# Songs about to play come first; the library fills in slowly behind them.
CACHE_NOW = ThreadPoolExecutor(2)
CACHE_IDLE = ThreadPoolExecutor(1)
CACHING = set()


def cached_audio(video):
    for ext in AUDIO_EXTS:
        path = os.path.join(AUDIO_DIR, f"{video}.{ext}")
        if os.path.exists(path):
            return path
    return None


def prune_audio():
    try:
        files = []
        for name in os.listdir(AUDIO_DIR):
            path = os.path.join(AUDIO_DIR, name)
            st = os.stat(path)
            # Leftovers of an interrupted download.
            if name.endswith((".part", ".ytdl")) and time.time() - st.st_mtime > 3600:
                os.remove(path)
                continue
            files.append((st.st_mtime, st.st_size, path))
        total = sum(f[1] for f in files)
        for _, size, path in sorted(files):
            if total <= AUDIO_BUDGET:
                break
            os.remove(path)
            total -= size
    except OSError:
        pass


def cache_audio(video, idle):
    try:
        if cached_audio(video):
            return
        if idle:
            time.sleep(2)  # go easy on YouTube when nobody is waiting

        song = song_for(video)
        if song is None:
            return
        if cached_audio(video):
            return

        def run(signed):
            opts = ydl_opts({
                "skip_download": False,
                "format": "bestaudio/best",
                # Saved under the id the app asks for, even when it's a video's.
                "outtmpl": os.path.join(AUDIO_DIR, video + ".%(ext)s"),
                "noprogress": True,
            }, signed=signed)
            with yt_dlp.YoutubeDL(opts) as d:
                d.download(["https://www.youtube.com/watch?v=" + song["id"]])

        os.makedirs(AUDIO_DIR, exist_ok=True)
        with_fallback(run)
        prune_audio()
    except Exception as error:
        print(f"cadence: caching {video} failed: {error}", file=sys.stderr)
    finally:
        with STREAM_LOCK:
            CACHING.discard(video)


def op_cache(req):
    """Saves songs' audio to the cache in the background."""
    idle = req.get("idle", False)
    for video in req.get("videos") or []:
        with STREAM_LOCK:
            if video in CACHING:
                continue
            CACHING.add(video)
        (CACHE_IDLE if idle else CACHE_NOW).submit(cache_audio, video, idle)
    return True


# ------------------------------------------------------------------ intros
#
# The first seconds of a song, saved ahead of a click: the app plays them at
# once and joins the stream behind them, so nothing has to load first. Getting
# one also leaves the song's stream looked up and ready for that click.

INTRO_DIR = os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "lumen-cadence/intro")
INTRO_SECONDS = 10.5  # a little over what the app plays from it (10 s)
INTRO_BUDGET = 400 * 1024 ** 2
# Songs on screen come first; the library fills in slowly behind them.
INTRO_NOW = Newest(3, keep=24)
INTRO_IDLE = ThreadPoolExecutor(1)
INTRO_CUT = ThreadPoolExecutor(3)
INTROS = set()  # asked for this run


def intro_path(video):
    return os.path.join(INTRO_DIR, video + ".mka")


def prune_intros():
    try:
        files = [(st.st_mtime, st.st_size, p) for p in (os.path.join(INTRO_DIR, n) for n in os.listdir(INTRO_DIR))
                 for st in [os.stat(p)]]
        total = sum(f[1] for f in files)
        for _, size, path in sorted(files):
            if total <= INTRO_BUDGET:
                break
            os.remove(path)
            total -= size
    except OSError:
        pass


def cut_intro(video, result):
    """Copies the stream's first seconds (no re-encoding) to the intro cache."""
    try:
        path = intro_path(video)
        part = path + ".part"
        os.makedirs(INTRO_DIR, exist_ok=True)
        command = ["ffmpeg", "-y", "-v", "error", "-nostdin"]
        agent = (result.get("headers") or {}).get("User-Agent")
        if agent:
            command += ["-user_agent", agent]
        command += ["-rw_timeout", "15000000", "-i", result["url"], "-map", "0:a:0", "-c", "copy",
                    "-t", str(INTRO_SECONDS), "-f", "matroska", part]
        done = subprocess.run(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL, timeout=60).returncode == 0
        if done and os.path.getsize(part) > 1024:
            os.replace(part, path)
            prune_intros()
        elif os.path.exists(part):
            os.remove(part)
    except Exception as error:
        print(f"cadence: intro for {video} failed: {error}", file=sys.stderr)
    finally:
        with STREAM_LOCK:
            INTROS.discard(video)


def make_intro(video, idle):
    try:
        if os.path.exists(intro_path(video)) or cached_audio(video):
            raise StopIteration
        if idle:
            time.sleep(2)  # go easy on YouTube when nobody is waiting
        song = song_for(video)
        if song is None:
            raise StopIteration
        # The best audio, shared with a click that's looking it up too.
        future, result = stream(song["id"], INNER)
        if result is None:
            result = future.result()
    except BaseException as error:
        if not isinstance(error, StopIteration):
            print(f"cadence: intro for {video} failed: {error}", file=sys.stderr)
        with STREAM_LOCK:
            INTROS.discard(video)
        return
    # YouTube refuses the URL for a few seconds; wait without holding a worker.
    wait = (result.get("available_at") or 0) + 0.3 - time.time()
    timer = threading.Timer(max(wait, 0), lambda: INTRO_CUT.submit(cut_intro, video, result))
    timer.daemon = True
    timer.start()


def op_intro(req):
    """Saves the first seconds of songs in the background."""
    idle = req.get("idle", False)
    videos = req.get("videos") or []
    # The newest-first pool runs the top of the list last-in, so submit it last.
    for video in (videos if idle else reversed(videos)):
        with STREAM_LOCK:
            if video in INTROS or os.path.exists(intro_path(video)):
                continue
            INTROS.add(video)
        if idle:
            INTRO_IDLE.submit(make_intro, video, True)
        else:
            future = INTRO_NOW.submit(make_intro, video, False)
            # Dropped as stale: it may be asked for again later.
            future.add_done_callback(lambda f, v=video: f.cancelled() and INTROS.discard(v))
    return True


def op_cookies(req):
    global COOKIES
    COOKIES = req.get("spec") or None
    with STREAM_LOCK:
        STREAMS.clear()
    return True


# --------------------------------------------------------------- downloads


def tag(path, t, art_path):
    try:
        import mutagen
        from mutagen.easyid3 import EasyID3  # noqa: F401  (registers mp3 keys)
    except ImportError:
        return
    try:
        audio = mutagen.File(path, easy=True)
        if audio is None:
            return
        if audio.tags is None:
            audio.add_tags()
        audio["title"] = t.get("title", "")
        if t.get("artists"):
            audio["artist"] = t["artists"]
        if t.get("album"):
            audio["album"] = t["album"]
        audio.save()
    except Exception:
        traceback.print_exc(file=sys.stderr)
    if not art_path or not os.path.exists(art_path):
        return
    try:
        data = open(art_path, "rb").read()
        if path.endswith(".mp3"):
            from mutagen.id3 import ID3, APIC
            tags = ID3(path)
            tags.add(APIC(encoding=3, mime="image/jpeg", type=3, desc="Cover", data=data))
            tags.save()
        elif path.endswith(".m4a"):
            from mutagen.mp4 import MP4, MP4Cover
            m = MP4(path)
            m["covr"] = [MP4Cover(data, imageformat=MP4Cover.FORMAT_JPEG)]
            m.save()
        elif path.endswith(".opus"):
            import base64
            from mutagen.flac import Picture
            from mutagen.oggopus import OggOpus
            pic = Picture()
            pic.type, pic.mime, pic.data = 3, "image/jpeg", data
            o = OggOpus(path)
            o["metadata_block_picture"] = [base64.b64encode(pic.write()).decode()]
            o.save()
    except Exception:
        traceback.print_exc(file=sys.stderr)


def safe(name):
    name = re.sub(r'[/\\\0:*?"<>|]', "_", name).strip(" .")
    return name[:180] or "Untitled"


def op_download(req):
    t, folder, fmt = req["track"], req["folder"], req.get("format", "m4a")
    song = song_for(t["id"])
    if song is None:
        raise RuntimeError(NO_SONG)
    if song["id"] != t["id"]:
        t = {**t, **{k: v for k, v in song.items() if v}}
    os.makedirs(folder, exist_ok=True)
    base = safe(f"{t['artists']} - {t['title']}" if t.get("artists") else t["title"])
    target = os.path.join(folder, f"{base}.{fmt}")
    if os.path.exists(target):
        return {"path": target}
    rid = req["id"]

    def hook(d):
        if d.get("status") == "downloading":
            total = d.get("total_bytes") or d.get("total_bytes_estimate") or 0
            if total:
                send({"id": rid, "progress": min(d.get("downloaded_bytes", 0) / total, 1.0) * 0.9})

    post = [{"key": "FFmpegExtractAudio", "preferredcodec": fmt, "preferredquality": "0" if fmt != "mp3" else "320"}]

    def run(signed):
        opts = ydl_opts({
            "skip_download": False,
            "outtmpl": os.path.join(folder, base + ".%(ext)s"),
            "progress_hooks": [hook],
            "postprocessors": post,
            "writethumbnail": False,
        }, signed=signed)
        if fmt == "m4a":
            opts["format"] = "bestaudio[ext=m4a]/bestaudio/best"
        with yt_dlp.YoutubeDL(opts) as d:
            d.download(["https://www.youtube.com/watch?v=" + t["id"]])

    with_fallback(run)
    send({"id": rid, "progress": 0.95})
    art_path = None
    if t.get("art"):
        art_path = os.path.join(folder, f".{base}.cover.jpg")
        url = re.sub(r"=w\d+-h\d+", "=w1000-h1000", t["art"])
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-i", url, "-frames:v", "1", "-q:v", "2", art_path],
                       stdin=subprocess.DEVNULL, timeout=30)
    tag(target, t, art_path)
    if art_path and os.path.exists(art_path):
        os.remove(art_path)
    return {"path": target}


# -------------------------------------------------------------------- loop

OPS = {
    "search": op_search, "suggest": op_suggest, "home": op_home, "album": op_album,
    "playlist": op_playlist, "artist": op_artist, "radio": op_radio, "stream": op_stream,
    "prefetch": op_prefetch, "cookies": op_cookies, "download": op_download, "art": op_art,
    "cache": op_cache, "intro": op_intro,
}
DOWNLOADS = ThreadPoolExecutor(2)


def handle(req):
    rid = req.get("id")
    try:
        data = OPS[req["op"]](req)
        send({"id": rid, "ok": True, "data": data})
    except Exception as error:
        message = str(error).strip().splitlines()[0] if str(error).strip() else type(error).__name__
        message = re.sub(r"^ERROR: (\[\w+\] \S+: )?", "", message)
        print(f"cadence: {req.get('op')} failed:", file=sys.stderr)
        traceback.print_exc(file=sys.stderr)
        send({"id": rid, "ok": False, "error": message})


def warm_up():
    """Loads yt-dlp's YouTube extractor ahead of the first song."""
    try:
        ydl(False).get_info_extractor("Youtube")
    except Exception:
        pass


def main():
    if FIRST_RUN:
        # Audio cached before Cadence swapped videos for songs may be a video's.
        for name in os.listdir(AUDIO_DIR) if os.path.isdir(AUDIO_DIR) else []:
            try:
                os.remove(os.path.join(AUDIO_DIR, name))
            except OSError:
                pass
        save_songs()
    send({"id": 0, "ok": True, "data": "ready"})
    INNER.submit(warm_up)
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except ValueError:
            continue
        op = req.get("op")
        if op in ("prefetch", "cache"):
            handle(req)
        elif op == "download":
            DOWNLOADS.submit(handle, req)
        elif op == "art":
            ART.submit(handle, req)
        else:
            FRONT.submit(handle, req)
    os._exit(0)


if __name__ == "__main__":
    main()
