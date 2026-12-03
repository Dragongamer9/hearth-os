# The Hearth Store as the only store on the PC (approved Dec 3, 2026)

The owner, Dec 3: "i want to make our Store the only store on the PC, meaning i want Flatpacks in our store under a
Flatpack section and i want an Appimage section as well that seaches the online app image store, make me some new and
improved mockups for the hearth store", "make them look good and unique", then "I like it lets do it". Built in the
Hearth Store app (hosts/hearth-ui/apps/store); ships as a Hearth Store update of the Store itself (red flag 14).
Flatpak and FUSE 2 are already in the image. Sources: hearth-workspace hearth/mockups/2026-12-03-store-one-store.

Mockups: hearth-store-one-store/store-1-home.png, hearth-store-one-store/store-2-flatpak.png, hearth-store-one-store/store-3-flatpak-app.png, hearth-store-one-store/store-4-appimage-search.png, hearth-store-one-store/store-5-appimage-app.png, hearth-store-one-store/store-6-search-everywhere.png, hearth-store-one-store/store-7-library.png, hearth-store-one-store/store-8-settings.png, hearth-store-one-store/store-9-controller.png
Release: next

## The look (every page)
- [ ] Colour by source: Hearth ember (#ff7a2f), Flatpak cobalt (#6e8bff), AppImage jade (#34d6a6)
- [ ] The page's glow at the top in the colour of where you are (Everything warm, Flatpak cobalt, AppImage jade)
- [ ] Every app icon sits on a soft glow in its source's colour
- [ ] Get buttons in the source's colour with a soft shadow; Update and Installed chips
- [ ] Titles in Bricolage Grotesque (bundled, SIL OFL); everything else in Inter
- [ ] Top bar: the Hearth Store mark, the switcher (Everything, Hearth, Flatpak, AppImage, each with its coloured dot; the one you're on raised with an underline in its colour), "Search every store at once" with Ctrl K, Library with its count, Settings, window buttons
- [ ] The from-badge (a glowing dot and Hearth / Flatpak / AppImage) wherever an app's source is shown
- [ ] The verified tick on Flathub apps whose makers Flathub has checked

## 1. Home
- [ ] "What do you want on this PC?" and the line under it
- [ ] The big search (Try a game launcher, a video editor, a browser…) with Search
- [ ] "People here look for" with suggestions that search when pressed
- [ ] Three lanes: Hearth (count of apps and parts, its line, three apps), Flatpak (count on Flathub, three apps), AppImage ("Searched online", three apps), each tinted in its colour, with Get / Update / Installed

## 2. Flatpak
- [ ] "Flatpak" title and its line (sandbox, updates here, shared parts downloaded once)
- [ ] Verified makers only switch; sort (Most installed)
- [ ] Categories with counts: Everything, Games, Make things, Work, Internet, Watch and listen, Learn, For developers, Tools
- [ ] The pick this week: big icon, name, line, two pictures, Get, size and "plays with a controller in Game Mode"
- [ ] The apps in two columns: icon, name with verified tick, line, Get / Installed / Update

## 3. A Flatpak's page
- [ ] Back to Flatpak, its category
- [ ] Big icon, name, "by" its maker with verified on Flathub, from-badge, licence and controller chips
- [ ] Three pictures from Flathub
- [ ] About it
- [ ] "Also comes as an AppImage" with its version, size, not sandboxed, See the AppImage
- [ ] Get with For me / For everyone on this PC; download and on-disk size, shared parts already here
- [ ] What it can reach: the internet, folders, controllers, graphics card, microphone, each Allowed / Asks, in plain words
- [ ] Change what it can reach (works: flatpak override, per app)
- [ ] Version and when, Updates (here), Licence, its Flathub id

## 4. AppImage
- [ ] "AppImage" title and its line (one file, AppImageHub online, checked, Applications folder, apps and Game Mode)
- [ ] The search box searching AppImageHub online as you type, with how many found
- [ ] Filters with counts: All, Updates itself, Hearth checks for updates, Test versions
- [ ] Results: icon, name, maker, version, size, how it updates, Get
- [ ] "<apps> are Flatpaks too" with Show the Flatpaks
- [ ] Before you get one: not sandboxed, checked against what its maker published, asks before running one that isn't signed

## 5. An AppImage's page
- [ ] Back to the results
- [ ] Big icon, name, maker, from-badge, licence, how it updates
- [ ] Not sandboxed warning with Get the Flatpak instead (when there is one)
- [ ] Three pictures, About it
- [ ] Get with its size and "nothing else to install"
- [ ] What happens when you get it: download from the maker, check signature and checksum, save to Applications, add to apps, menu and Game Mode (each step ticked as it happens)
- [ ] Version and when, Updates (only the changed parts, in Library), Removing it (file goes, your projects stay), Listed at

## 6. One search, three stores
- [ ] The search word as the title and how many across the three stores
- [ ] Filters with counts: All, Hearth, Flatpak, AppImage
- [ ] Best match with why (the Flatpak first when it comes both ways), Get the Flatpak and AppImage buttons
- [ ] A column per store with its from-badge and count; "Nothing else from Hearth matches"

## 7. Library
- [ ] "Library" with apps, updates, restart and when checked; Check now; Update all N
- [ ] Filters: Updates, Everything, Hearth, Flatpak, AppImage, with counts
- [ ] Every update in one list: Hearth apps and parts, Flatpaks, Flatpak shared platforms, AppImages; old to new, what's new or size; from-badge; Update in its colour
- [ ] What's updating now with its progress and Pause
- [ ] Space used per store (a bar in the three colours) and Free unused shared parts
- [ ] Flatpaks and AppImages you had before are listed too, with their updates; nothing moved

## 8. Store settings
- [ ] Where apps come from: Hearth (always on), Flathub, Flathub test versions, AppImageHub, Only show verified Flatpaks
- [ ] The only store on this PC: the line, and flathub.org links, .flatpakref files, .AppImage files and appimage.github.io links open in the Hearth Store
- [ ] Updates: Look for updates (every 6 hours), Update Flatpaks by themselves (off), Update AppImages by themselves (off), Clear out unused shared parts (off)
- [ ] AppImages: Keep them in (Applications, Change), Put them in Game Mode, Ask before running one that isn't signed
- [ ] Flatpaks: Install for (Just me / everyone, asks for the admin password)

## 9. With a controller
- [ ] Flatpak in big tiles: big icons, names, lines, Get / Installed / Update ready
- [ ] Big category pills
- [ ] The focused tile raised with a cobalt ring
- [ ] Button hints: A Get, B Back, X About it, Y Search, LB/RB between Everything, Hearth, Flatpak, AppImage
