# The Hearth Store as the only store on the PC (approved Dec 3, 2026)

The owner, Dec 3: "i want to make our Store the only store on the PC, meaning i want Flatpacks in our store under a
Flatpack section and i want an Appimage section as well that seaches the online app image store, make me some new and
improved mockups for the hearth store", "make them look good and unique", then "I like it lets do it". Built in the
Hearth Store app (hosts/hearth-ui/apps/store); ships as a Hearth Store update of the Store itself (red flag 14).
Flatpak and FUSE 2 are already in the image. Sources: hearth-workspace hearth/mockups/2026-12-03-store-one-store.

Mockups: hearth-store-one-store/store-1-home.png, hearth-store-one-store/store-2-flatpak.png, hearth-store-one-store/store-3-flatpak-app.png, hearth-store-one-store/store-4-appimage-search.png, hearth-store-one-store/store-5-appimage-app.png, hearth-store-one-store/store-6-search-everywhere.png, hearth-store-one-store/store-7-library.png, hearth-store-one-store/store-8-settings.png, hearth-store-one-store/store-9-controller.png
Release: next

## The look (every page)
- [x] Colour by source: Hearth ember (#ff7a2f), Flatpak cobalt (#6e8bff), AppImage jade (#34d6a6) — hosts/hearth-ui/apps/store/src/one.rs: "pub const COBALT: Color"
- [x] The page's glow at the top in the colour of where you are (Everything warm, Flatpak cobalt, AppImage jade) — hosts/hearth-ui/apps/store/src/one.rs: "fn with_glow"
- [x] Every app icon sits on a soft glow in its source's colour — hosts/hearth-ui/apps/store/src/one.rs: "/// An app's icon on a soft glow in its source's colour"
- [x] Get buttons in the source's colour with a soft shadow; Update and Installed chips — hosts/hearth-ui/apps/store/src/one.rs: "fn get_btn"
- [x] Titles in Bricolage Grotesque (bundled, SIL OFL); everything else in Inter — hosts/hearth-ui/apps/store/src/one.rs: "pub const FONT_XB"
- [x] Top bar: the Hearth Store mark, the switcher (Everything, Hearth, Flatpak, AppImage, each with its coloured dot; the one you're on raised with an underline in its colour), "Search every store at once" with Ctrl K, Library with its count, Settings, window buttons — hosts/hearth-ui/apps/store/src/one.rs: "Search every store at once"
- [x] The from-badge (a glowing dot and Hearth / Flatpak / AppImage) wherever an app's source is shown — hosts/hearth-ui/apps/store/src/one.rs: "fn from_badge"
- [x] The verified tick on Flathub apps whose makers Flathub has checked — hosts/hearth-ui/apps/store/src/one.rs: "/// Flathub's verified tick."

## 1. Home
- [x] "What do you want on this PC?" and the line under it — hosts/hearth-ui/apps/store/src/one.rs: "What do you want on this PC?"
- [x] The big search (Try a game launcher, a video editor, a browser…) with Search — hosts/hearth-ui/apps/store/src/one.rs: "Try a game launcher, a video editor, a browser…"
- [x] "People here look for" with suggestions that search when pressed — hosts/hearth-ui/apps/store/src/one.rs: "People here look for"
- [x] Three lanes: Hearth (count of apps and parts, its line, three apps), Flatpak (count on Flathub, three apps), AppImage ("Searched online", three apps), each tinted in its colour, with Get / Update / Installed — hosts/hearth-ui/apps/store/src/one.rs: "fn lane_hearth"

## 2. Flatpak
- [x] "Flatpak" title and its line (sandbox, updates here, shared parts downloaded once) — hosts/hearth-ui/apps/store/src/one.rs: "Apps from Flathub, each in a sandbox"
- [x] Verified makers only switch; sort (Most installed) — hosts/hearth-ui/apps/store/src/one.rs: "Verified makers only"
- [x] Categories with counts: Everything, Games, Make things, Work, Internet, Watch and listen, Learn, For developers, Tools — hosts/hearth-ui/apps/store/src/one.rs: "fn all_cats"
- [x] The pick this week: big icon, name, line, two pictures, Get, size and "plays with a controller in Game Mode" — hosts/hearth-ui/apps/store/src/one.rs: "The pick this week"
- [x] The apps in two columns: icon, name with verified tick, line, Get / Installed / Update — hosts/hearth-ui/apps/store/src/one.rs: "for pair in rest.chunks(2)"

## 3. A Flatpak's page
- [x] Back to Flatpak, its category — hosts/hearth-ui/apps/store/src/one.rs: "format!(\"Flatpak, {cat}\")"
- [x] Big icon, name, "by" its maker with verified on Flathub, from-badge, licence and controller chips — hosts/hearth-ui/apps/store/src/one.rs: "verified on Flathub"
- [x] Three pictures from Flathub — hosts/hearth-ui/apps/store/src/one.rs: "let shots = d.map(|d| d.screenshots.clone())"
- [x] About it — hosts/hearth-ui/apps/store/src/one.rs: "title2(\"About it\""
- [x] "Also comes as an AppImage" with its version, size, not sandboxed, See the AppImage — hosts/hearth-ui/apps/store/src/one.rs: "Also comes as an AppImage"
- [x] Get with For me / For everyone on this PC; download and on-disk size, shared parts already here — hosts/hearth-ui/apps/store/src/one.rs: "to download{}. "
- [x] What it can reach: the internet, folders, controllers, graphics card, microphone, each Allowed / Asks, in plain words — hosts/hearth-ui/apps/store/src/flathub.rs: "pub fn parse_reach"
- [x] Change what it can reach (works: flatpak override, per app) — hosts/hearth-ui/apps/store/src/one.rs: "Change what it can reach"
- [x] Version and when, Updates (here), Licence, its Flathub id — hosts/hearth-ui/apps/store/src/one.rs: "\"On Flathub\""

## 4. AppImage
- [x] "AppImage" title and its line (one file, AppImageHub online, checked, Applications folder, apps and Game Mode) — hosts/hearth-ui/apps/store/src/one.rs: "One file that runs without installing"
- [x] The search box searching AppImageHub online as you type, with how many found — hosts/hearth-ui/apps/store/src/one.rs: "found online"
- [x] Filters with counts: All, Updates itself, Hearth checks for updates, Test versions — hosts/hearth-ui/apps/store/src/one.rs: "pill(&p, \"Updates itself\""
- [x] Results: icon, name, maker, version, size, how it updates, Get — hosts/hearth-ui/apps/store/src/one.rs: "let ver = hub_pick(a, x)"
- [x] "<apps> are Flatpaks too" with Show the Flatpaks — hosts/hearth-ui/apps/store/src/one.rs: "Flatpaks too"
- [x] Before you get one: not sandboxed, checked against what its maker published, asks before running one that isn't signed — hosts/hearth-ui/apps/store/src/one.rs: "Before you get one"

## 5. An AppImage's page
- [x] Back to the results — hosts/hearth-ui/apps/store/src/one.rs: "Back to the results"
- [x] Big icon, name, maker, from-badge, licence, how it updates — hosts/hearth-ui/apps/store/src/one.rs: "let how = hub_how(a, x);"
- [x] Not sandboxed warning with Get the Flatpak instead (when there is one) — hosts/hearth-ui/apps/store/src/one.rs: "Get the Flatpak instead"
- [x] Three pictures, About it — hosts/hearth-ui/apps/store/src/one.rs: "x.screenshots.get(i)"
- [x] Get with its size and "nothing else to install" — hosts/hearth-ui/apps/store/src/one.rs: "nothing else to install."
- [x] What happens when you get it: download from the maker, check signature and checksum, save to Applications, add to apps, menu and Game Mode (each step ticked as it happens) — hosts/hearth-ui/apps/store/src/one.rs: "What happens when you get it"
- [x] Version and when, Updates (only the changed parts, in Library), Removing it (file goes, your projects stay), Listed at — hosts/hearth-ui/apps/store/src/one.rs: "\"Listed at\""

## 6. One search, three stores
- [x] The search word as the title and how many across the three stores — hosts/hearth-ui/apps/store/src/one.rs: "across the three stores"
- [x] Filters with counts: All, Hearth, Flatpak, AppImage — hosts/hearth-ui/apps/store/src/one.rs: "pill(&p, \"Hearth\", Some(hearth.len())"
- [x] Best match with why (the Flatpak first when it comes both ways), Get the Flatpak and AppImage buttons — hosts/hearth-ui/apps/store/src/one.rs: "Best match"
- [x] A column per store with its from-badge and count; "Nothing else from Hearth matches" — hosts/hearth-ui/apps/store/src/one.rs: "Nothing else from Hearth matches"

## 7. Library
- [x] "Library" with apps, updates, restart and when checked; Check now; Update all N — hosts/hearth-ui/apps/store/src/one.rs: "format!(\"Update all {n_up}\")"
- [x] Filters: Updates, Everything, Hearth, Flatpak, AppImage, with counts — hosts/hearth-ui/apps/store/src/one.rs: "pill(&p, \"Updates\", Some(n_up)"
- [x] Every update in one list: Hearth apps and parts, Flatpaks, Flatpak shared platforms, AppImages; old to new, what's new or size; from-badge; Update in its colour — hosts/hearth-ui/apps/store/src/one.rs: "Flatpak shared platforms"
- [x] What's updating now with its progress and Pause — hosts/hearth-ui/apps/store/src/one.rs: "look::btn(&p, \"Pause\""
- [x] Space used per store (a bar in the three colours) and Free unused shared parts — hosts/hearth-ui/apps/store/src/one.rs: "Free unused shared parts"
- [x] Flatpaks and AppImages you had before are listed too, with their updates; nothing moved — hosts/hearth-ui/apps/store/src/one.rs: "Nothing was moved."

## 8. Store settings
- [x] Where apps come from: Hearth (always on), Flathub, Flathub test versions, AppImageHub, Only show verified Flatpaks — hosts/hearth-ui/apps/store/src/one.rs: "Only show verified Flatpaks"
- [x] The only store on this PC: the line, and flathub.org links, .flatpakref files, .AppImage files and appimage.github.io links open in the Hearth Store — hosts/hearth-ui/apps/store/src/opens.rs: "pub fn with_defaults"
- [x] Updates: Look for updates (every 6 hours), Update Flatpaks by themselves (off), Update AppImages by themselves (off), Clear out unused shared parts (off) — hosts/hearth-ui/apps/store/src/one.rs: "Clear out unused shared parts"
- [x] AppImages: Keep them in (Applications, Change), Put them in Game Mode, Ask before running one that isn't signed — hosts/hearth-ui/apps/store/src/one.rs: "Put them in Game Mode"
- [x] Flatpaks: Install for (Just me / everyone, asks for the admin password) — hosts/hearth-ui/apps/store/src/one.rs: "\"Install for\""

## 9. With a controller
- [x] Flatpak in big tiles: big icons, names, lines, Get / Installed / Update ready — hosts/hearth-ui/apps/store/src/one.rs: "fn flatpak_pad"
- [x] Big category pills — hosts/hearth-ui/apps/store/src/one.rs: "fring(a, &format!(\"cat:{n}\")"
- [x] The focused tile raised with a cobalt ring — hosts/hearth-ui/apps/store/src/one.rs: "/// The focus ring in the colour of where you are"
- [x] Button hints: A Get, B Back, X About it, Y Search, LB/RB between Everything, Hearth, Flatpak, AppImage — hosts/hearth-ui/apps/store/src/one.rs: "\"Everything, Hearth, Flatpak, AppImage\""
