# Hearth Theater

Hearth Theater (`hosts/hearth-theater`: a Rust core, its windows drawn by Chromium) is your own wall of video sites. You add a site by pasting its
link; Theater then lists that site's shows, movies and videos on its own home screen, as rows of cards you browse with
the controller. Choosing a card opens that title's page full screen in Theater's viewer, where it plays on the site
itself. Game Mode opens it from its menu (Theater), full screen (`hosts/hearth-core/src/theater.rs`).

## Using it

- **Add a site**: Menu (or the Add site button), paste or type the link, pick a shelf (Anime, TV, Movies, Other). The
  name, picture and icon come from the site's page. Theater then reads what the site lists (a row of grey cards and
  "Reading the site…" shows meanwhile).
- **Home (All)**: Continue (titles and sites you opened, newest first), Favorites, then each site's own rows, named
  after its sections ("Popular", "New episodes", genre headings...) or "From <site>" when it has none, and last Your
  sites (the site tiles). Each card shows the poster, the name, and the episode count or year when the site gives them.
- **Shelves**: LB/RB moves between All, Anime, TV, Movies, Other, Favorites and Search. A shelf shows the rows of the
  sites on it, then its site tiles.
- **Cards**: A watches (the title's page opens in the viewer), X makes it a favorite, Y has options (watch, favorite,
  open the site, the site's options).
- **A site's options** (Y on its tile, or from a card): Refresh now (read its titles again), Show or hide its rows,
  edit its name/link/shelf, get its picture again, Remove from Theater (its catalog, posters and kept titles go too).
- **Search** (View, or the Search tab): type with the Hearth on-screen keyboard (A on the field). What your sites list
  is searched at once ("In your sites"); when typing stops (or on Search), each site that has its own search page is
  asked too, and its results show as "Results from <site>".
- **The viewer**: left stick moves the pointer, A clicks (hold A to drag), B goes back a page (or leaves the page's
  own full screen), right stick or D-pad up/down scrolls, D-pad left/right skips the video 10 s back/ahead, X
  play/pause, Y puts the video full screen (again: back), LB/RB back/forward, RT the on-screen keyboard (it docks
  under the page and types into the field you clicked; B or Done closes it), Menu shows these hints, View returns to
  Theater.

## How it's built

- `/usr/bin/hearth-theater` (what Game Mode and the app menu start) starts the window app: Hearth's own Chromium,
  `/usr/lib/hearth-electron/hearth-electron --hearth-theater` (the Electron build that draws Game Mode on Nvidia;
  `hosts/electron/src/start.js` picks Theater's `hosts/hearth-theater/electron/main.js`, carried in its
  `resources/theater`). The window app starts `hearth-theater --core-stdio`, the core (`src/main.rs`): sites,
  catalogs, posters and the pointer, one JSON object a line over stdin/stdout (the lines are listed at the top of
  `src/main.rs`).
- **Why Chromium, not WebKitGTK** (what Theater used until now, through Tauri): on Nvidia RTX 50 cards WebKitGTK's
  drawing fails (WebKit bug 303811, the same reason Game Mode draws with Chromium there, docs/RENDERERS.md), so
  Theater's window stayed empty; bot checks (Cloudflare Turnstile, hCaptcha, reCAPTCHA) often loop on WebKitGTK; and
  its pages could only be given pretend clicks. Chromium is already in both images, so nothing new is downloaded.
  Game Mode only shows Theater when both programs are there (`hosts/hearth-core/src/theater.rs`).
- **The main window** is Theater's home screen (`ui/index.html`, with `electron/preload.js` giving it the same calls
  it had from Tauri). **The viewer** shows the site full screen as a view in the same window, with nothing of
  Theater's put into the site. The controller is read by Theater's own page underneath (`ui/viewer-pad.js`); the
  pointer it moves is a **real mouse** made by the core (`src/pointer.rs`): a uinput device, "Hearth Theater
  pointer" (as Game Mode's controller mouse), or XTest on an X11 display without /dev/uinput. So every click is the
  system's own and trusted, wherever it lands: frames from other sites, video players, popups and captchas.
  A hint bar and messages show in small views on top. Play/pause, skipping and full screen run a short script in the
  frame with the biggest video only when you press X, Y or ◀ ▶, and never in a bot check's or captcha's frame.
- **Bot checks**: Theater says it is the Chromium it is (a plain Chrome user agent of the version drawing, without
  Electron's name; no automation switches, so `navigator.webdriver` is false), keeps its own cookies and sign-ins
  between runs (`~/.local/share/hearth-theater/chromium`, never Hearth's own window's profile), opens sign-in and
  check popups as real windows with the same cookies (other new tabs, mostly ads, are refused; links to the same site
  open in the viewer), and never runs its scripts on challenge pages ("Just a moment…", Cloudflare's, DDoS-Guard's)
  or in captcha frames (Cloudflare, hCaptcha, reCAPTCHA, Arkose, DataDome...; `electron/rules.js`). Sites may use full
  screen and the pointer lock; nothing else (no camera, microphone, location or notifications).
- **Its log**: `~/.local/share/hearth-theater/theater.log` (kept under 2 MB), and the "Hearth Theater" section of Send
  logs: when it started and how, the renderer and graphics card Chromium got, pages loaded or failed (addresses
  without their query), bot checks seen, popups, the pointer (which kind, or why there is none) and the core.
  A Theater that can't start or crashes stays in its own log: it's a separate program and never affects Game Mode.

## How a site's catalog is read

Theater reads a site the way a browser shows it, in its own Chromium, with the same cookies and sign-ins as the
viewer: a hidden window loads the site's page and runs `src/reader.js` in an isolated world (the page can't see it),
and nothing else fetches the page. On a bot check it waits for the check to pass, without running anything on it;
when it doesn't pass by itself, the catalog says to open the site in the viewer once, then Refresh now.
There is no server and no separate scraper. The reader looks for titles in this order:

1. **schema.org JSON-LD** on the page (Movie, TVSeries, TVSeason, TVEpisode, VideoObject; ItemList names become rows);
2. **Open Graph / Twitter cards** of the pages the site links to (for links without a picture), and **oEmbed** when a
   page has no picture of its own;
3. the **RSS/Atom feeds** the site advertises (the feed's title is the row's name);
4. the site's **sitemap** (robots.txt's Sitemap lines or /sitemap.xml), when the rest found fewer than 12 titles;
5. **repeated cards**: a link with a picture and a name, grouped under the section heading they sit under.

It also reads up to five of the site's own browse pages from its menu (Popular, New, Movies, Genres...) and "See all"
links, with the same session. It finds the site's search from its **OpenSearch** description, or its search form.
What it hands back is checked in `src/lib.rs` (`sanitize`): web addresses only, names tidied, rows of the same name
joined, each title once per row, at most 24 rows, 60 titles a row and 400 a site.

- **Kept**: `~/.local/share/hearth-theater/catalog/<site>.json` per site; posters in `art/c-<site>/` (up to 160 a
  site, saved once and kept while the site still lists them; until then a card loads the poster from the site);
  titles you opened or made favorites in `titles.json`.
- **Refreshed**: in the background when Theater starts, for catalogs older than six hours (one site at a time); right
  after a site is added or its link changes; and with Refresh now.
- `hearth-theater --read-catalogs` reads every site's catalog without a window, saves it and quits (CI uses it).

## Your Jellyfin

Add a site shows **Your Jellyfin** at the top: the Jellyfin servers Theater finds by itself on your Tailscale (your
home server's first: the Hearth Storage server Hearth Link knows), on your home network (Jellyfin's own discovery,
UDP 7359) and on this device (port 8096). **Connect** uses Jellyfin's Quick Connect: Theater shows a 6-digit code,
you approve it in Jellyfin while signed in there (its page or the Jellyfin app: Settings › Quick Connect; it must be
turned on in Jellyfin's Dashboard › General), and Theater is signed in. It never sees your password.

- The sign-in (Jellyfin's token for Theater) is kept in `jellyfin/<site>.json`, readable by you only, and never
  synced: on each of your devices you connect once (a Jellyfin that came from another device shows Connect again in
  Add a site). Removing the tile forgets it.
- Its rows come from Jellyfin's own lists through its API, not the page reader: **Continue watching** (with a bar for
  where you stopped and the time left), **Next up**, **Recently added**, **Movies** and **Shows**. Search asks
  Jellyfin. Posters are its own pictures, saved like any site's.
- A title opens in Jellyfin's own web player on that server, so where you stopped is kept by Jellyfin and every
  device carries on there. The first time, the viewer may ask you to sign in to Jellyfin's page (Quick Connect works
  there too); after that it stays signed in like any site.
- Older Jellyfin (10.8) and newer (10.9+) both work: each list is asked for at its new address first, then the old.
- `src/jf.rs` (no network: addresses, items, rows, time left, finding) and `src/remote.rs` (the talking).

## Sync with your devices

The chip beside Theater's name (**Synced · N devices**) opens **Sync with your devices**. Your sites (name, link,
shelf, favorite, the rows you hid, Jellyfin or not), favorite titles and Continue go to your other Hearth devices
through **Hearth Link** (the devices you paired in Settings › Hearth Link; friends' devices never get them). When your
home server is one of them it carries changes between devices that are never on at the same time, and the dialog
says "Through <server> (your home server) over Tailscale".

- Pictures and how often you opened something aren't synced (each device gets its own); sign-ins never are.
- Newest change wins, per site and per title. Removing a site on one device removes it on the others. A site added on
  two devices separately with the same link stays as the one you already had.
- Hearth Link reads `sites.json` and `titles.json` and leaves what came from another device in `link-inbox.json`;
  Theater puts it in place when it starts and every 20 seconds while it runs (both under `link-inbox.lock`), so
  nothing is ever written over a list Theater holds. **Sync now** asks Hearth Link to sync right away.
- **The switch is per device.** Off writes `sync-off`: this device's sites stay out of sync and nothing more comes in,
  and nothing is removed anywhere. On again, it syncs from then on.

## What it doesn't do, and sites that won't list well

- Theater only lists the links a site's pages show and opens those pages to watch, as a browser does. It never
  downloads or rips video, and has no site-specific scrapers: it doesn't get past sign-ins, paywalls, DRM or ads.
- **Sign-ins**: sign in on the site in the viewer, then choose Refresh now. When a site shows a sign-in form and lists
  (almost) nothing, Theater says so.
- **DRM**: what plays is up to the site and Chromium (Electron has no Widevine); DRM-protected streams may not play
  in the viewer, whatever Theater lists.
- Sites built entirely with scripts that load their lists late, or only after scrolling a lot, may list only part of
  what you see (Theater waits for the page and scrolls it a little; its browse pages are read without running their
  scripts). Sites that answer only to their own apps list nothing; such a site still opens and works in the viewer.
  Bot checks that need a click are passed in the viewer with the pointer, as in any browser.
- Search uses the site's own search page; sites whose search only works with scripts may show no results there (what
  they list is still searched).

## The truck (Hearth Truck)

Hearth Truck (hosts/android/truck) has its own Theater for the truck's 1200 × 1920 portrait screen, touch first
(approved mockups docs/mockups/hearth-truck-theater, checklist docs/mockups/checklists/hearth-truck-theater.md). It uses
the parts shared with Hearth TV (hosts/android-shared/hearth-theater): the website viewer's set-up, the ad and pop-up
blocker and its list, where a page may go, and the catalog reader, which runs this Theater's own `src/reader.js` in a
hidden web view (copied into the APK when it's built) and checks what it gives back the way `src/lib.rs` does.

- **Where**: the Theater card or tile on the Cards and Tiles layouts, Apps in the bar, Quick settings, and
  Settings › Theater (its own section).
- **Home**: the truck's state (Parked · P · 0 mph, or Moving), today's count of ads and pop-ups stopped, Add a site,
  Search all your sites (your sites' lists at once, then each site's own search when typing stops), the shelves (All,
  Anime, TV, Movies, Other, Favorites), Continue (with how far you got, from the site's own player), Favorites, each
  site's rows (grey cards while it's read; why, with Try again and Open the site, when it can't be), Your sites and Add
  a site. Tap a card for its page; hold it for Watch, Favorite, its page, Take out of Continue and Site options. Hold a
  site's tile for its options (Open the site, Refresh now, Show or hide its rows, Edit, Remove from Theater).
- **A title's page**: the poster, kind, episodes or year, the site's own words, Watch (or Resume) on the site,
  Favorite, Open the site, Site options, Take out of Continue, Also on your other sites (the same name in their lists),
  More from its row.
- **The viewer**: the title's page on its own site, with a strip on top (Back, the title, the blocker's count, the
  star, full screen ⤢; the page's own video full screen works too, and Back leaves it).
- **Pause video while driving** (Settings › Theater; the owner, Dec 12: on when it comes, "if someone wants to watch
  while they drive they should be able to"): with it on, the picture is covered as soon as the truck moves ("Video
  pauses while driving — sound keeps playing", with Pause sound and Back to Theater) and comes back by itself when
  you're parked. Parked: 1.5 mph or less and the gear in P; with no gear read, standing still for 3 seconds. The speed
  is the truck's own (CAN box or OBD) when it's fresh, else the GPS's (every second while the viewer is open); a
  reading older than 5 seconds, or none, counts as moving. The first time it's turned off, a note says once that video
  the driver can see while moving is distracting and against the law in most states (Turn off / Keep on); his choice
  stands, and nothing turns it back on or off by itself (`DriveGate.kt`).
- **Kept**: theater/theater.json (sites, Continue, Favorites) and theater/catalog/<site>.json with Hearth Truck's safe
  file (atomic, a .bak, never written over a file that couldn't be read); posters in the app's cache.
- **Not yet**: sites added on the truck stay on the truck; sharing them with your PC and TV through Hearth Link is a
  later idea. A video inside another site's frame doesn't report how far you got.
- Tests: `TheaterTests.kt` (Pause video while driving, the setting and its note, sites, Continue, Favorites, the safe
  file), the shared `CatalogTest.kt`, `AdBlockTest.kt`, `WebNavTest.kt`; pictures of every page in hearth-truck.yml
  (`tools/pictures.sh`, `new-theater-*`).

## Tests

- `tests/jellyfin.mjs` (apps-create.yml): a pretend Jellyfin and the real core: finding it, Quick Connect, its rows
  with where you stopped, search, opening in Jellyfin's player, and sync's inbox put in place at start.
- `cargo test --lib`: catalog tidying, rows, search addresses, kept titles and files (`src/lib.rs`).
- `cargo test --lib` also covers the window app's lookup, the log and the pointer's commands.
- `node --test electron/rules.test.js`: the user agent, bot-check and captcha addresses, the popup rules, log
  addresses and permissions.
- `tests/pages.mjs` (Chromium, in `apps-create.yml`): the reader on four local test sites from `tests/fixtures`
  (served by `tests/serve.mjs`): JSON-LD, Open Graph cards, RSS with a sitemap, and plain repeated cards; checks the
  rows each gives, then shows them on Theater's home screen, moves around, makes a favorite, hides a row, searches,
  and picks a card (it must open that title's page). Then the viewer's controller (`ui/viewer-pad.js`) with a stand-in
  controller: the pointer, A (button down and up), scrolling, every button, the keyboard, and the home screen leaving
  the controller alone meanwhile. Its screenshots are posted as notices.
- The same workflow runs the real app (its core and its windows in Electron 38, as Hearth's build runs them) under
  Xvfb: `--read-catalogs` against those test sites (the saved catalogs and posters are checked), its home screen (a
  screenshot), and **the real pointer**: `tests/pointer.mjs` serves a page with a frame from another site holding a
  button that only takes real clicks (`isTrusted`); Theater opens it in the viewer (`--open`), its pointer (XTest
  there) moves onto the button and A is pressed the way the controller does; the page's title must say a real click
  arrived.
- Never against real streaming sites, and never signed in to anything.
