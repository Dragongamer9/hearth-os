# Hearth Truck: the new look, everything one tap away (approved Dec 11, 2026)

The owner, Dec 11, 2026, of all the boards: "i like them all even the first couple before, give me a menu i can switch
styles in the setting, NOT the current way with looks is at the moment. Give me the ability to change the colors as
well". Hearth Truck (hosts/android/truck), shipped as its own test and main updates. Sources: hearth-workspace
hearth-truck/mockups/2026-12-11-new-look (new-look.html, more.html, more2.html). Every layout and bar is picked on
its own in Settings › Style (and Quick settings), with the colors on their own too.

Mockups: hearth-truck-new-look/1-drive-maps.jpg, hearth-truck-new-look/1b-drive-music.jpg, hearth-truck-new-look/2-one-bar.jpg, hearth-truck-new-look/3-climate.jpg, hearth-truck-new-look/4-quick-settings.jpg, hearth-truck-new-look/more-a-map-first.jpg, hearth-truck-new-look/more-b-cockpit.jpg, hearth-truck-new-look/more-c-cards-edit.jpg, hearth-truck-new-look/more-d-night.jpg, hearth-truck-new-look/more-your-truck.jpg, hearth-truck-new-look/more-trip-fuel.jpg, hearth-truck-new-look/more2-1-orbit.jpg, hearth-truck-new-look/more2-2-rail.jpg, hearth-truck-new-look/more2-3-lanes.jpg, hearth-truck-new-look/more2-4-outrun.jpg, hearth-truck-new-look/more2-5-rugged.jpg, hearth-truck-new-look/more2-bar1-curved.jpg, hearth-truck-new-look/more2-bar2-side.jpg, hearth-truck-new-look/more2-bar3-knobs.jpg, hearth-truck-new-look/more2-bar4-pill.jpg, hearth-truck-new-look/more2-bar5-slim.jpg
Release: next

Everything here still needs testing on the stereo (the climate codes, the stereo's bars hiding, live Maps).

## Settings › Style (the owner's menu), and Colors
- [x] Settings has a Style section (not the old looks picker): layout, bar and colors, each its own (in Settings › Personalization since Dec 24, as on the PC) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "HearthRow(\"h-truck\", \"Home layout\""
- [x] Style page: the Layout, each with a small live picture of the real screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun Mini(width: Dp, look: Look, style: StyleNow"
- [x] Style page: the Bottom bar picked on its own (or the layout's own), each with a small live picture — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun MiniBar("
- [x] Style in Quick settings too (layout, bar, colors and the color swatches) (in Settings › Personalization since Dec 24, as on the PC) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "val HEARTH_ACCENTS"
- [x] Color presets: each style's own colors, then the 17 looks from before — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "val COLOR_PRESETS: List<Look>"
- [x] Your own colors: accent, background, cards, text, warning — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Style.kt: "listOf(\"Accent\", \"Background\", \"Cards\", \"Text\", \"Warning\")"
- [x] A color wheel and brightness, swatches, and hex entry — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun ColorWheel("
- [x] Hex entry that says when it isn't a color yet — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Not a color yet"
- [x] A live picture of the colors while editing — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Lab(\"How it looks\""
- [x] Reset to the style's colors — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Reset to the style's colors"
- [x] Colors saved and remembered across restarts, applied to every page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "fun Look.withColors(c: Colors5): Look"
- [x] The look he had keeps working: it carries on as his color preset — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "carries on as his colors"

## Board 2: the one bar
- [x] Home (the stereo's home screen, or Hearth Truck's main screen when it is the home screen) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "Intent.CATEGORY_HOME"
- [x] Back (a page in Hearth Truck; on the main screen, back to the app you came from) — hosts/android/truck/src/main/java/dev/hearthos/truck/MainActivity.kt: "Page.Main -> activity.moveTaskToBack(true)"
- [x] Apps (the stereo's apps, inside Hearth Truck) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "fun AppsPage("
- [x] Driver and passenger temperatures: tap for the climate page, hold and slide to step — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "fun Modifier.tempGesture("
- [x] Defrost, Air, the fan ‹ 3 ›, A/C, Recirc — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "BarKey(\"defrost\", \"Defrost\", ctl.lit(ClimateKey.FrontDefrost))"
- [x] Volume ‹ 18 ›: the real level (the steering wheel too), tap the number to mute — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "android.media.VOLUME_CHANGED_ACTION"
- [x] Lit = on in the truck right now, with the glowing line under it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "Box(Modifier.size(30.dp, 4.dp)"
- [x] Climate not read yet: the temperatures show -- (never a guess) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "if (s.isEmpty()) return \"--\""
- [x] A button that can't work is greyed and says why, with a button to open the stereo's climate page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "Note(whyNot, \"Open the stereo's climate page\", run = openStereo)"
- [x] In every look (Carbon & ember, Night HUD, Daylight glass, Hearth and the rest) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "fun barBrush(l: Look): Brush"
- [x] On every Hearth Truck page — hosts/android/truck/src/main/java/dev/hearthos/truck/MainActivity.kt: "dev.hearthos.truck.ui.bar.BarFrame(barStyle, ctl) { body() }"
- [x] The stereo's own two bars hidden while Hearth Truck is in front (Hide the stereo's bars, on) — hosts/android/truck/src/main/java/dev/hearthos/truck/MainActivity.kt: "c.hide(WindowInsetsCompat.Type.systemBars())"
- [x] Checked live: says when the stereo kept its bars — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "\"The stereo kept them\""
- [x] The climate buttons press the truck's own (the stereo's broadcast and GM key codes) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "const val ACTION = \"UI_NUM_CHWY_UI4_NAVI_sendCarAirKey\""

## Board 3: the climate page (as the owner's truck has it: his decisions, Dec 11, after trying test 89)
The owner: no AUTO, MAX A/C, heated or cooled seats, ECO or separate outside air on his truck (they're gone); the
air direction is one row of toggles with Windshield (front defrost) added; SYNC stays as Hearth Truck's own; MODE and
MODE back are no longer buttons (used inside the toggles only).
- [x] Climate, live from the truck, the outside temperature (or waiting for the truck's climate) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "\"Live from the truck\""
- [x] Power (On/Off) and close — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "\"power\", lit(ClimateKey.Power)"
- [x] Driver and passenger temperatures with − and + (held: steps every 400 ms) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "TempBlock(\"Passenger\", ctl.passenger"
- [x] SYNC: Hearth Truck's own (the truck has none): keeps the passenger matched to the driver, remembered — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "fun matchPassenger(read: () -> Climate?"
- [x] A/C and Recirculate — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"Recirculate\", \"recirc\""
- [x] Where the air goes: Face, Face + feet, Feet, Feet + windshield, Windshield, one lit at a time from the truck — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "enum class AirMode("
- [x] Each sets that direction: its own code once, then MODE until the truck shows it (at most 6, stopping when nothing changes) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "fun driveAirMode(target: AirMode"
- [x] Fan: − the rising bars lit to its speed, the number, + — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "fun FanBars("
- [x] Defrost: MAX and rear (front defrost is the Windshield toggle) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"Rear defrost\", \"rdefrost\""
- [x] Every code sent goes in the log with the stereo's climate before and after — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "climate after ${key.words}"

## Board 4: Quick settings
- [x] The top: time, date, where the readings come from, Quick — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Common.kt: "fun TopStrip("
- [x] Quick settings and All settings › — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "HearthButton(\"All settings\", \"h-settings\")"
- [x] Hide the stereo's bars, Darker at night, Say warnings out loud, Open when the truck starts (Open when the truck starts is in Settings › System since Dec 24) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "QTile(\"h-moon\", \"Darker at night\""
- [x] Darker at night really dims after sunset — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Sun.kt: "fun isNight("
- [x] The look swatches (now the color presets) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun Swatch(look: Look"
- [x] Volume: the slider at the real level, the number, Mute — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun VolumeSlider("
- [x] Play a PC · Hearth Stream: each PC with Play, or Wake when asleep — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun PcsBlock("
- [x] Updates, Send logs, Talk to Claude, Find truck data, Warnings, Your truck (found by the search box since Dec 24) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "rank(SETTINGS, w"
- [x] Screenshot and Split screen only while Shizuku is running (Apps) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "only while Shizuku is running"

## Board 1: Drive (the first new-look board)
- [x] The top: turn signals at each end, time and date, CAN box + OBD, outside temperature, Quick — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Common.kt: "if (signals) SignalArrow(true, sig == \"left\" || sig == \"hazards\", l.good)"
- [x] Live Google Maps card on top: a virtual display of its own through a Shizuku user service, touched there (Search here and the rest are Maps' own) — hosts/android/truck/src/main/java/dev/hearthos/truck/maps/LiveMapsService.kt: "dm.createVirtualDisplay(\"Hearth Truck Maps\", w, h, dpi, surface, basic)"
- [x] Touches on the card go to that display (injectInputEvent with its display id) — hosts/android/truck/src/main/java/dev/hearthos/truck/maps/LiveMapsService.kt: "ev.javaClass.getMethod(\"setDisplayId\", Int::class.javaPrimitiveType).invoke(ev, id)"
- [x] Maps started on it (setLaunchDisplayId through am start --display) — hosts/android/truck/src/main/java/dev/hearthos/truck/maps/LiveMapsService.kt: "\"am\", \"start\", \"--display\", id.toString()"
- [x] Full screen and Maps ▾ (Google Maps, Waze, Apple Maps through CarPlay) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "val MAPS_CHOICES = listOf(MapsApps.GOOGLE to \"Google Maps\", MapsApps.WAZE to \"Waze\", MapsApps.CARPLAY to \"Apple Maps (CarPlay)\")"
- [x] Without Shizuku: the reason, and Maps opened beside Hearth Truck (split screen) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "ChipButton(\"Beside (split screen)\")"
- [x] The dots: swipe the top card to Music (or tap a dot) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "fun Dots(count: Int, on: Int"
- [x] Speed on its ring (0–120 mph), RPM on the outer ring, mph, gear · rpm — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "fun SpeedRing(r: Readings, size: Dp"
- [x] The truck from above with tire pressures at the corners (lit by pressure), doors lit when open — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "fun TruckAbove(r: Readings"
- [x] Coolant, Transmission, Oil pressure, Battery, Fuel with miles left and its bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "Lab(\"Fuel · \" + (b.rangeMi?.let { \"%,d mi left\".format(it) } ?: \"-- mi left\"))"
- [x] The warnings strip: All clear, No codes, Doors shut, Tires OK, Oil life, Lights on — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "fun WarnStrip(b: Board"
- [x] Eight one-tap tiles: Play a PC, Trouble codes, Your truck, Trip & fuel, Towing, Laptop & Xbox (Theater in its place since Dec 12, the owner's word; Laptop & Xbox in Apps), Talk to Claude, Quick settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/BoardData.kt: "TileItem(\"gear\", \"Quick settings\", \"Quick settings\", \"Look, bars, night…\", false)"
- [x] Play a PC is one tap: the PC that's on plays straight away — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/BoardData.kt: "if (on.size == 1) HearthLink.play("
- [x] Three quick switches: Stereo's bars hidden, Darker at night, Say warnings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/BoardData.kt: "Triple(\"speak\", \"Say warnings\""

## Board 1b: Drive, swiped to Music
- [x] Now playing from any player: its art, the app · playing, title, artist (MediaSessionManager through the notification listener) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Music.kt: "msm.getActiveSessions(comp(ctx))"
- [x] The progress line with the time and length — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "Lab(if (n != null) mmss(pos) else \"--:--\""
- [x] Previous, play/pause, next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "MediaIcon(if (n?.playing == true) \"pause\" else \"play\", Color(0xFF0A0E2C), 56.dp)"
- [x] Open (the player) and Other player ▾ — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "ChipButton(\"Other player ▾\")"
- [x] Without notification access: the button to allow it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "ChipButton(\"Allow it\", prime = true) { openNotificationAccess(ctx) }"
- [x] Any player that shows "now playing" — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "Lab(\"Any player that shows \\\"now playing\\\"\", 22.sp)"

## Board A: Map first
- [x] The map two thirds of the screen, the next turn card over it, Maps ▾, ⤢, ♪ Music — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "MapButton(if (music) \"Map\" else \"♪ Music\")"
- [x] The slim gauge strip: speed · gear, RPM, Coolant, Trans, Oil, Fuel — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "StripValue(\"Fuel\", r.fuelPct"
- [x] The drawer: the warnings line, Swipe up for more, the eight tiles, the quick switches under them — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "Lab(if (open) \"Swipe down to close\" else \"Swipe up for more\")"

## Board B: Cockpit
- [x] The truck on the road in its own paint (like the stereo's Sports mode) under the big speed ring, mph · gear · rpm — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "// the truck, from behind (translate 600, 630)"
- [x] Coolant and Trans with bars at the left, Oil and Fuel (miles left) at the right — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "SideGauge(\"Fuel\", r.fuelPct"
- [x] Maps and Music as small cards — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "fun SmallMusic(modifier: Modifier)"
- [x] The warnings line, the eight tiles, the three switches as words — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "Text(if (sw.first) \"On\" else \"Off\""

## Board C: Cards you arrange
- [x] Cards in your own order and sizes, saved and remembered — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Style.kt: "const val DEFAULT_CARDS = \"maps:wide,speed:half,music:half,truck:half,engine:half,fuel:third,warnings:third,pc:third\""
- [x] Editing your layout: Reset and Done (saved when Done is tapped) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "Lab(\"Editing your layout\", 25.sp"
- [x] Hold a card to move it, Drop here on another card's place — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "detectDragGesturesAfterLongPress("
- [x] − takes a card off; the corner (⋮⋮) makes it wider, narrower or tall — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "if (kotlin.math.abs(dy) > 60) next = next.copy(tall = dy > 0)"
- [x] Add a card: Trip & fuel, Trouble codes, Towing, Laptop & Xbox, Talk to Claude, Quick switches, Outside & climate, Tires, Battery, Clock, Upkeep — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "Text(\"＋ Add a card\""

## Board D: Night
- [x] The next turn (arrow, distance, road), huge speed, MPH · gear, the RPM line — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "fontSize = 420.sp, fontFamily = mono"
- [x] Only a warning when one is on (rising per minute, what to do, tap to see it) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "\"Rising ${it.roundToInt()}° a minute · \""
- [x] Nothing else until something needs you; tap anywhere for the full screen; the bar stays dimmed — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/MoreBoards.kt: "Text(\"Nothing else until something needs you · tap anywhere for the full screen\""

## Your truck and Trip & fuel in the new look
- [x] Your truck: the truck from above, each tire's card (psi, °F), doors, lights, battery, oil life, outside, rear sensors, odometer, four tiles, health — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "fun TruckNewPage(app: TruckApp"
- [x] Trip & fuel: this trip (Reset trip, Trips on the map, Recordings), mpg over the last 10 drives (towing in amber), fuel, this month, fill-ups (Add a fill-up) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewPages.kt: "fun TripNewPage(app: TruckApp"
- [x] The pages from before stay in Settings › More (3D truck, the trip log, the gauges, the Maps page) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "val MORE_PAGES = listOf(Page.Gauges, Page.Maps, Page.Truck3D, Page.TripLog)"

## Orbit
- [x] The round watch face: speed, rpm on the orange ring, mph · gear · rpm, coolant, trans, oil, all clear, fuel arc — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// fuel along the bottom of the face"
- [x] The ring of satellites: Maps, Music, Play a PC, Codes, Your truck, Trip & fuel, Towing, Laptop, Claude, Quick — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// the satellites round the dial"
- [x] The map lens and now playing, the three round switches — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// the three round switches"

## Rail
- [x] The left rail: Drive, Maps, Music, Truck, Codes, Trip, Tow, Play PC, Laptop, Quick; Home, Back, Apps — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "ri(\"home\", \"Home\", click = ctl.home)"
- [x] The map with the next turn and now playing, Speed, the four readings, Your truck, Quick, Trip & fuel — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "(monthCost(app)?.let { \"$%,.0f\".format(it) } ?: \"--\") to \"this month\""

## Lanes
- [x] 01 Drive (huge speed and the next turn), 02 Map, 03 Music, 04 Truck, 05 Go (the chips), the lane index — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "band(1460, 220, \"05 Go\")"

## Outrun
- [x] The sun with the speed, the grid floor, MPH · gear, the RPM blocks — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// rpm as glowing blocks (the last four the red zone)"
- [x] The readings printout, the wireframe map, the now playing line, the numbered menus with [X] switches, scan lines — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// scan lines over everything (drawn only, never touched)"

## Rugged
- [x] The speedometer and tachometer with needles, fuel, coolant, oil and trans gauges — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "private fun DrawScope.rugDial("
- [x] The warning lamps (lit only when something's wrong) and All clear, the map in a bezel (swipe for Music), the switches, the rubber buttons, now playing — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/StyleBoards.kt: "// the lamps: lit only when something's wrong; ALL CLEAR otherwise"

## Bar 1: curved, with a raised Home
- [x] Icons curving up around a big raised Home: Back, Apps, driver temperature, air, fan; A/C, defrost, recirculate, passenger, volume — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun CurvedBar(ctl: BarCtl"
- [x] Tap a temperature: the climate fans out of the bar (every button on two arcs, the temperature with − and +) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun CurvedFan(ctl: BarCtl"

## Bar 2: the side bar
- [x] The climate up the right edge (temperatures with ▲▼, power, A/C, defrost, air, recirculate, fan, volume); Home, Back and Apps on it unless the layout has a rail — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun SideBar(ctl: BarCtl, nav: Boolean"
- [x] The panel to its left for everything else (every button, the fan) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "Text(\"CLIMATE · OPENS FROM THE SIDE BAR\""

## Bar 3: knobs
- [x] Temperature knobs at each end, turned a degree at a time (each step the truck's own button), with the temperature shown while turning — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun KnobPopup(which: String"
- [x] A/C, Defrost, Recirc, Air and the fan between; Home, Back, Apps and volume — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun KnobsBar(ctl: BarCtl"

## Bar 4: floating pill and climate tab
- [x] The floating pill (Back, Home, Apps, volume) and the climate tab on top — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun PillBar(ctl: BarCtl"
- [x] Swipe the tab up (or tap it) for the climate sheet; swipe down to put it away — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "fun PillSheet(ctl: BarCtl"

## Bar 5: slim while driving
- [x] Slim while the truck moves, grows when touched, slims again after 5 seconds; stays big when parked; snaps with Reduce motion — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "val h by animateDpAsState(if (big) 300.dp else 96.dp, if (snapIt) snap() else tween(250), label = \"slim\")"
- [x] The grown bar: both temperatures with ▲▼, A/C, defrost, air, recirculate, Home, Back, Apps, fan and volume; holding a temperature opens the climate page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "RugKey(200, 110, click = null, hold = ctl.openClimate)"

## The owner's truck model (Dec 11: his own truck, one piece; only colours and lights change)
- [x] His model (truck.glb) in the app, through three's glTF loader — hosts/android/truck/src/main/assets/truck/truck.html: "loader.load('./truck.glb'"
- [x] Painted his colour (the paint material tinted) — hosts/android/truck/src/main/assets/truck/truck.html: "if (m.name === 'paint') { paintMat = m; m.color.set(paint); }"
- [x] Each lamp lit from the truck: headlights, tail and brake lights, turn signals blinking with the signal — hosts/android/truck/src/main/assets/truck/truck.html: "lamp('turn_signal_front_left', COL.amber, L)"
- [x] Open doors, hood and tailgate as glowing outlines with a label (nothing moves) — hosts/android/truck/src/main/assets/truck/truck.html: "new THREE.Box3Helper(g, new THREE.Color(warn))"
- [x] Everywhere the new look shows the truck: Cockpit (from behind on the road), Your truck (from above), Drive's truck card, the Cards and Rail truck cards, the 3D truck page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "fun TruckModel(app: TruckApp, r: Readings, view: String"
- [x] The stereo's own Silverado first (read at run time from its launcher, never copied): doors and hood open on it, its lamps lit; the owner's truck.glb when it isn't there — hosts/android/truck/src/main/java/dev/hearthos/truck/data/StereoModel.kt: "const val ENTRY = \"assets/poly/Lamborghini/Chevrolet.glb\""

## Recents (the owner, Dec 11: "needs a button that shows me all open apps")
- [x] A Recents button on every bar, beside Home, Back and Apps — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "BarKey(\"recents\", \"Recents\", false, width = 68.dp, onClick = ctl.recents)"
- [x] It opens Hearth Truck's own Open apps, never Android's Recents (that brought the stereo's two bars back; Dec 11) — hosts/android/truck/src/main/java/dev/hearthos/truck/MainActivity.kt: "recents = { page = Page.OpenApps }"
- [x] Otherwise Open apps: the open apps, tap to switch, × to close; without Shizuku it says why with the buttons to turn it on — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "fun OpenAppsPage(go: (Page) -> Unit)"

## Hearth Truck as the home screen (the owner, Dec 11: "i want our Launcher to become the new default one")
- [x] Make Hearth Truck the home screen: with Shizuku set directly, otherwise Android's Home app list — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "cmd package set-home-activity --user 0"
- [x] Back to the stereo's launcher (never turned off, so there's always a home) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "Row2(\"Back to the stereo's launcher\""
- [x] Apps lists every app with its icon, search, hold for App info, and the stereo's own launcher — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "The stereo's own launcher ("

## Our bar over every app (the owner, Dec 11: "i want our bottom bar to replace the stock one too")
- [x] The chosen bar drawn over other apps (Display over other apps, asked with a button), hidden while Hearth Truck is in front — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY"
- [x] Home opens Hearth Truck, Back in the app in front (screen control or Shizuku), Apps, Recents, the climate and volume — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "input keyevent 4"
- [ ] The stereo's own bar hidden everywhere through this firmware's own reversible switch (being looked into, read only; until then our bar sits over it and the stereo's bar is left alone)

## Truck data, one tap away (every CAN / OBD signal live; the page from feature/truck-canbus)
- [x] The readings' source in the top strip (CAN box + OBD) opens Truck data, on every new-look screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Common.kt: "StripPill(onClick = LocalOpenData.current)"
