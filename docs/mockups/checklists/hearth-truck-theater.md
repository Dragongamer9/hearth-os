# Hearth Truck: Theater (approved Dec 12, 2026)

The owner, Dec 12, 2026 (8:42 am): "Also need to include a version of our Theater in it as well"; (8:43) "can't
enforce that, if someone wants to watch while they drive they should be able to" (Pause video while driving is a
setting, on when it comes, with a one-time note); (8:47) of the four boards: "looks good". Hearth Truck
(hosts/android/truck) with the parts shared with Hearth TV (hosts/android-shared/hearth-theater). Sources:
hearth-workspace hearth-truck/mockups/2026-12-12-theater (theater.html). Titles, sites and posters on the boards are
made-up stand-ins.

Mockups: hearth-truck-theater/1-theater-home.jpg, hearth-truck-theater/2-title-page.jpg, hearth-truck-theater/3a-while-driving.jpg, hearth-truck-theater/3b-setting-and-note.jpg
Release: next

Everything here still needs testing on the stereo.


## Board 1 · Theater home
- [x] The time, the date and the truck's real state (Parked · P · 0 mph, or Moving) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterParts.kt: "DriveGate.Why.Parked -> listOfNotNull(\"Parked\", d.gear"
- [x] Quick, top right — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterParts.kt: "Text(\"Quick\", color = l.soft, fontSize = 25.sp)"
- [x] "Theater" title — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "Text(\"Theater\", color = l.text, fontSize = 64.sp"
- [x] The shield: ads and pop-ups stopped today — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterParts.kt: "\"$n ads and pop-ups stopped today\""
- [x] ＋ Add a site (link and shelf) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "ActButton(\"＋ Add a site\", height = 76.dp, size = 24.sp) { adding = true }"
- [x] Search all your sites (their lists at once, then each site's own search) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "placeholder = { Text(\"Search all your sites\""
- [x] Shelves: All, Anime, TV, Movies, Other, ★ Favorites — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "(listOf(\"All\") + SHELVES + \"Favorites\")"
- [x] Continue, newest first, with progress bars and time left — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "RowHead(\"Continue\", \"what you opened, newest first\")"
- [x] ★ Favorites row with its count and stars on the posters — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "RowHead(\"★ Favorites\", \"${favs.size}\")"
- [x] Each site's own rows (Popular, New episodes…) with See all › — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "more = if (r.items.size > 6) ({ seeAll = site.id to r.name }) else null"
- [x] Grey cards while a site is read ("Reading the site…") — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterParts.kt: "RowHead(name, \"Reading the site…\")"
- [x] Your sites: tiles with letter, name, shelf and titles, and Add a site — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "RowHead(\"Your sites\", \"${shown.size} on this screen\")"
- [x] Tap a card for its page, hold it for its options; swipe rows — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterParts.kt: "combinedClickable(onLongClick = hold, onClick = tap)"
- [x] Opened from Apps in the bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "ChipButton(\"Theater\", prime = true) { go(Page.Theater) }"
- [x] Opened from Quick settings: its search finds Theater (the tile moved to Hearth's home when quick settings became the PC's, approved Dec 24) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "Page.Theater, Page.Claude"
- [x] Theater tile on the Tiles layout and card on the Cards layout — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"theater\" -> App(\"theater\""
- [x] Theater tile on the default Drive main screen, in Laptop & Xbox's place (the owner, Dec 12: "replace laptop and xbox with theater") — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/BoardData.kt: "TileItem(\"theater\", \"Theater\", \"Theater\", theaterLine("

## Board 2 · A title's page
- [x] Back to Theater — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "StripPill(onClick = { go(Page.Theater) })"
- [x] Poster, kind (shelf · series), name, episodes · year · on the site — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "KIND_WORDS[item.kind]?.lowercase()"
- [x] The site's own words (description) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "if (item.desc.isNotEmpty()) Text(item.desc"
- [x] When you opened it last, and which rows it's in — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "\"You opened it last ${whenWords(it)}\""
- [x] Watch on <site> (Resume when the player said where you were) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "\"Watch on ${site?.name ?: \"the site\"}\""
- [x] Favorite (★, tap again to take off) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "if (kept?.fav == true) \"Favorite ✓\" else \"Favorite\""
- [x] Open the site, Site options, Take out of Continue — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "ActButton(\"Take out of Continue\", Modifier.weight(1f), size = 24.sp)"
- [x] Also on your other sites — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "RowHead(\"Also on your other sites\", \"the same name, found in their lists\")"
- [x] More from its row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterTitle.kt: "RowHead(\"More from ${row.name.removePrefix(\"From \")}\""
- [x] Site options: Refresh now, Show or hide its rows, Edit, Remove from Theater — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterHome.kt: "ActButton(\"Remove from Theater\""
- [x] Watch plays on the site in the viewer with the ad and pop-up blocker — hosts/android-shared/hearth-theater/src/main/java/dev/hearthos/theater/TheaterWeb.kt: "return if (AdBlock.blocked(request.url.host, pageSite)) AdBlock.empty() else null"
- [x] Favorites and Continue kept with the safe file — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Theater.kt: "private val safe = SafeFile(File(dir, \"theater.json\"))"

## Board 3a · While driving
- [x] The viewer strip: Back, title and episode, site, blocker count, ★, full screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "StripButton(\"full\") { TheaterNav.fullScreen.value = true }"
- [x] "Video pauses while driving — sound keeps playing" over the whole page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "\"Video pauses while driving —\\nsound keeps playing\""
- [x] Moving · 38 mph · D · from the CAN box (the real reading) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/DriveGate.kt: "if (it == \"GPS\") \"from GPS\" else \"from the $it\""
- [x] The picture comes back by itself when parked (P and 0 mph) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "\"The picture comes back by itself when you stop in Park (P and 0 mph).\""
- [x] Pause sound and Back to Theater — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "ActButton(\"Back to Theater\", Modifier.weight(1f), icon = \"chl\", onClick = back)"
- [x] Settings › Theater › Pause video while driving: On — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "\"Settings › Theater › Pause video while driving: On\""
- [x] When the speed can't be read: hidden until the truck says it's parked — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterViewer.kt: "so the picture stays hidden until it says you're parked."
- [x] Parked rules: fresh speed, P, or 3 s still with no gear; unknown counts as moving — hosts/android/truck/src/main/java/dev/hearthos/truck/data/DriveGate.kt: "if (sp == null) return State(false, if (openedAt != null && now - openedAt < CHECK_MS) Why.Checking else Why.NoSpeed, null, gear, null) to null"

## Board 3b · Settings › Theater and the note
- [x] Settings › Theater, its own section (Settings row and page) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "Pill(\"Open\", ember = true) { go(Page.TheaterSettings) }"
- [x] Pause video while driving switch (on when it comes) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "val theaterPauseWhileDriving: Boolean = true,"
- [x] Ad and pop-up blocker switch with today's count — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "SRow(\"shield\", \"Ad and pop-up blocker\""
- [x] Your sites › — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "SRow(\"apps\", \"Your sites\""
- [x] Read sites again · Now — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "SRow(\"update\", \"Read sites again\""
- [x] Clear Continue… — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "SRow(\"recents\", \"Clear Continue\""
- [x] Your other devices: sites stay on this screen (syncing a later idea) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "sharing them with your PC and TV is a later idea."
- [x] The one-time note: distracting and illegal in most states, Turn off / Keep on — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "Text(\"Turn off Pause video while driving?\""
- [x] The note shows once; his choice stands — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/theater/TheaterSettings.kt: "fun tap(nowOn: Boolean, noteShown: Boolean): Step = when { !nowOn -> Step.TurnOn; !noteShown -> Step.AskFirst; else -> Step.TurnOff }"
