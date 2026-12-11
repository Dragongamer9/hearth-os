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
- [x] Settings has a Style section (not the old looks picker): layout, bar and colors, each its own — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "Row2(\"Layout, bar and colors\""
- [x] Style page: the Layout, each with a small live picture of the real screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun Mini(width: Dp, look: Look, style: StyleNow"
- [x] Style page: the Bottom bar picked on its own (or the layout's own), each with a small live picture — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun MiniBar("
- [x] Style in Quick settings too (layout, bar, colors and the color swatches) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "ChipButton(\"Layout: ${style.layout.label} ›\""
- [x] Color presets: each style's own colors, then the 17 looks from before — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "val COLOR_PRESETS: List<Look>"
- [x] Your own colors: accent, background, cards, text, warning — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Style.kt: "listOf(\"Accent\", \"Background\", \"Cards\", \"Text\", \"Warning\")"
- [x] A color wheel and brightness, swatches, and hex entry — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "fun ColorWheel("
- [x] Hex entry that says when it isn't a color yet — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Not a color yet"
- [x] A live picture of the colors while editing — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Lab(\"How it looks\""
- [x] Reset to the style's colors — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Reset to the style's colors"
- [x] Colors saved and remembered across restarts, applied to every page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "fun Look.withColors(c: Colors5): Look"
- [x] The look he had keeps working: it carries on as his color preset — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "carries on as his colors"

## Board 2: the one bar
- [x] Home (the stereo's home screen; Hearth Truck stays open behind it) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Stereo.kt: "Intent.CATEGORY_HOME"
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
- [x] Checked live: says when the stereo kept its bars — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "The stereo kept its bars showing"
- [x] The climate buttons press the truck's own (the stereo's broadcast and GM key codes) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/ClimateKeys.kt: "const val ACTION = \"UI_NUM_CHWY_UI4_NAVI_sendCarAirKey\""

## Board 3: the climate page
- [x] Climate, live from the truck, the outside temperature (or waiting for the truck's climate) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "\"Live from the truck\""
- [x] Power (On/Off) and close — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "\"power\", lit(ClimateKey.Power)"
- [x] Driver and passenger temperatures with − and + (held: steps every 400 ms), SYNC between — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"SYNC\", \"sync\""
- [x] AUTO, A/C, MAX A/C, Recirculate — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"MAX A/C\", \"snow\""
- [x] Where the air goes: Face, Face + feet, Feet, Windshield + feet, MODE — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"Windshield + feet\", \"winfeet\""
- [x] Fan: − the rising bars lit to its speed, the number, + — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "fun FanBars("
- [x] Defrost: front, MAX, rear — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"Rear defrost\", \"rdefrost\""
- [x] Seats: driver and passenger, Heat 2 of 3, Heat and Cool — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "\"Heat $heat of 3\""
- [x] The rest of the stereo's codes (outside air, ECO, MODE back) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "ClimateBtn(\"Outside air\""
- [x] The line under it: every button the stereo's own, lit = on now — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/ClimatePage.kt: "Every button is the stereo's own climate button"

## Board 4: Quick settings
- [x] The top: time, date, where the readings come from, Quick — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Common.kt: "fun TopStrip("
- [x] Quick settings and All settings › — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "ChipButton(\"All settings ›\")"
- [x] Hide the stereo's bars, Darker at night, Say warnings out loud, Open when the truck starts — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "SwitchCard(\"power\", \"Open when the truck starts\""
- [x] Darker at night really dims after sunset — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Sun.kt: "fun isNight("
- [x] The look swatches (now the color presets) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun Swatch(look: Look"
- [x] Volume: the slider at the real level, the number, Mute — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun VolumeSlider("
- [x] Play a PC · Hearth Stream: each PC with Play, or Wake when asleep — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "fun PcsBlock("
- [x] Updates, Send logs, Talk to Claude, Find truck data, Warnings, Your truck — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickPage.kt: "QuickTile(null, \"Find truck data\""
- [x] Screenshot and Split screen only while Shizuku is running (Apps) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/AppsPage.kt: "only while Shizuku is running"

## Board 1: Drive (the first new-look board)
- [ ] The top: turn signals at each end, time and date, CAN box + OBD, outside temperature, Quick
- [ ] Live Google Maps card on top (Shizuku virtual display: touch, pan and search it), Search here and the rest are Maps' own
- [ ] Full screen and Maps ▾ (Waze, or Apple Maps through CarPlay)
- [ ] Without Shizuku: the reason, and Maps opened beside Hearth Truck (split screen) instead
- [ ] The dots: swipe the top card to Music
- [ ] Speed on its ring, mph, gear · rpm
- [ ] The truck from above with tire pressures at the corners
- [ ] Coolant, Transmission, Oil pressure, Battery, Fuel with miles left and its bar
- [ ] The warnings strip: All clear, No codes, Doors shut, Tires OK, Oil life, Lights on
- [ ] Eight one-tap tiles: Play a PC, Trouble codes, Your truck, Trip & fuel, Towing, Laptop & Xbox, Talk to Claude, Quick settings
- [ ] Three quick switches: Stereo's bars hidden, Darker at night, Say warnings

## Board 1b: Drive, swiped to Music
- [ ] Now playing from any player (its art, the app · playing, title, artist)
- [ ] The progress line with the time and length
- [ ] Previous, play/pause, next
- [ ] Open (the player) and Other player ▾
- [ ] Without notification access: the button to allow it

## Board A: Map first
- [ ] The map two thirds of the screen, the next turn over it, Maps ▾, full screen, Music
- [ ] The slim gauge strip: speed · gear, RPM, Coolant, Trans, Oil, Fuel
- [ ] The drawer: the warnings line, Swipe up for more, the eight tiles

## Board B: Cockpit
- [ ] The truck on the road (like the stereo's Sports mode) under the big speed ring, mph · gear · rpm
- [ ] Coolant and Trans with bars at the left, Oil and Fuel (miles left) at the right
- [ ] Maps and Music as small cards
- [ ] The warnings line, the eight tiles, the three switches as words

## Board C: Cards you arrange
- [ ] Cards in your own order, Edit layout (move, hide, the handles)

## Board D: Night
- [ ] The next turn (arrow, distance, road), huge speed, MPH · gear, the RPM line
- [ ] Only warnings (a warning card when one is on); nothing else until something needs you; tap for the full screen

## Your truck and Trip & fuel in the new look
- [ ] Your truck (new look)
- [ ] Trip & fuel (new look)

## Orbit
- [ ] The round watch face: speed, mph · gear · rpm, coolant, trans, oil, all clear, fuel arc
- [ ] The ring of satellites: Maps, Music, Play a PC, Codes, Your truck, Trip & fuel, Towing, Laptop, Claude, Quick
- [ ] The map and now-playing cards, the three round switches

## Rail
- [ ] The left rail: Drive, Maps, Music, Truck, Codes, Trip, Tow, Play PC, Laptop, Quick; Home, Back, Apps
- [ ] The map with the next turn and now playing, Speed, the four readings, Your truck, Quick, Trip & fuel

## Lanes
- [ ] 01 Drive (huge speed and the next turn), 02 Map, 03 Music, 04 Truck, 05 Go (the chips)

## Outrun
- [ ] The sun with the speed, the grid floor, MPH · gear, the RPM blocks
- [ ] The readings box, the map box, the now playing line, the numbered menus

## Rugged
- [ ] The speedometer and tachometer with needles, fuel, coolant, oil and trans gauges
- [ ] The warning lamps and All clear, the map, the switches, the tiles, now playing

## Bar 1: curved, with a raised Home
- [ ] Icons curving up around a big Home; the climate fans out when a temperature is tapped

## Bar 2: the side bar
- [ ] The climate up the right edge; the panel to its left for everything else

## Bar 3: knobs
- [ ] Temperature knobs at each end (turned a degree at a time), the buttons and fan, Home, Back, Apps and volume

## Bar 4: floating pill and climate tab
- [ ] The floating pill (Back, Home, Apps, volume) and the climate tab, swiped up as a sheet

## Bar 5: slim while driving
- [ ] Slim while the truck moves, grows when touched, slims again after a few seconds (snaps with Reduce motion)
