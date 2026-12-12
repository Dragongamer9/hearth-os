# Hearth Truck: six more layouts, six more bars and Settings › Look (approved Dec 12, 2026)

The owner, Dec 12, 2026 (5:44 am), of all thirteen boards: "that's fine, add them all". Hearth Truck
(hosts/android/truck), shipped as its own test and main updates. Sources: hearth-workspace
hearth-truck/mockups/2026-12-12-more-layouts (layouts.html, bars.html, look-picker.html). Two newer asks of his change
the boards: Stock stereo sits right before Maps on every layout and bar (Dec 12), and anything that belongs to a setting
opens Settings scrolled to that row (Dec 12, 5:39 am). Values on the boards are examples: the app shows only real
readings, and says what it can't read and why.

Mockups: hearth-truck-more-layouts/L1-tow-haul.jpg, hearth-truck-more-layouts/L2-calm.jpg, hearth-truck-more-layouts/L3-co-pilot.jpg, hearth-truck-more-layouts/L4-tiles.jpg, hearth-truck-more-layouts/L5-glass.jpg, hearth-truck-more-layouts/L6-trail.jpg, hearth-truck-more-layouts/B1-hard-keys.jpg, hearth-truck-more-layouts/B2-tab-bar.jpg, hearth-truck-more-layouts/B3-split-corners.jpg, hearth-truck-more-layouts/B4-icon-dock.jpg, hearth-truck-more-layouts/B5-glass.jpg, hearth-truck-more-layouts/B6-hvac-strip.jpg, hearth-truck-more-layouts/S-look-picker.jpg
Release: next

Everything here still needs testing on the stereo.

## Every layout and bar, registered once (one layout list, one bar list)
- [x] The six layouts in the one layout list, each with its own colors and bar, marked NEW — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Style.kt: "TowHaul(\"towhaul\", \"Tow & haul\""
- [x] The six bars in the one bar list, with the boards' heights (250, 180, 150, 170, 170, 230) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Style.kt: "Hvac(\"hvac\", \"HVAC strip\", \"Climate first: the temperatures big at each end\", tag = \"new · climate first\", height = 230, isNew = true)"
- [x] Each layout drawn by the main screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Main.kt: "dev.hearthos.truck.data.Layout.Trail -> TrailBoard(app, go)"
- [x] Each bar on every Hearth Truck page, its panel over the page — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "panel?.let { p -> NewBarPanel(style, ctl, p) { panel = null } }"
- [x] Each bar as the bar over every other app (a panel's page opens in Hearth Truck there) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "BarStyle.Keys, BarStyle.Tabs, BarStyle.Corners, BarStyle.Dock, BarStyle.Glass, BarStyle.Hvac -> NewBar(style, ctl, null) {}"
- [x] Stock stereo right before Maps on every new bar (the owner, Dec 12) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "// Stock stereo right before Maps (the owner, Dec 12)"
- [x] Stock stereo right before the map on every new layout (the strip before the map, and Stock stereo before Maps in the button rows) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "// the one-tap buttons (Stock stereo right before Maps, the owner, Dec 12)"
- [x] Stock stereo opens the truck's factory Chevy screen (else the stereo's launcher), says why when it can't — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "fun openStockNow(app: dev.hearthos.truck.TruckApp)"
- [x] Anything that belongs to a setting opens Settings at its row (tank size, the warnings, truck data, Look) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "openSettings(go, \"warnings\")"

## L1 Tow & haul (bar: Hard keys)
- [x] TOW / HAUL, what the truck says about the trailer and Tow/Haul (or not read) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "when (r.trailerPlugged) { true -> \"Trailer connected\"; false -> \"No trailer plugged in\"; null -> \"Trailer: not read\" }"
- [x] CAN box (opens Truck data), outside temperature, Settings chips — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "chip({ openAllSettings(go) }) { Icon(\"gear\", l.text, 30.dp); Text(\"Settings\""
- [x] The hazard stripe — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "// the hazard stripe"
- [x] The rig from above: the truck, the hitch (lit when the trailer's plugged in), the trailer — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Canvas(Modifier.at(226, 326, 140, 300)) { trailerTop("
- [x] The truck's four tires in psi (a low one amber, by Settings › Warnings) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Psi(112, 84, psi(r, Wheel.FrontLeft), \"FRONT L\""
- [x] The trailer's four tires keep their spots with "--" and a reason on tap (no trailer sensors) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Psi(x, y, \"--\", \"TRAILER\", false, false, noSensor)"
- [x] 7-pin: Connected / Not plugged in / not read, from the truck; lights: no sensor — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "null -> \"— (not read)\" to null"
- [x] Trailer tire: "No trailer sensors", tap to see why — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "const val NO_TRAILER_SENSORS = \"No trailer sensors\""
- [x] Transmission huge in °F, or "— (needs the OBD adapter)" (opens Settings at Truck data) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "if (tr == null) Text(\"— (needs the OBD adapter)\""
- [x] Its bar with Cool, Watch (Settings › Warnings' own, opens it there) and Hot 250 °F — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Text(\"Watch ${b.s.warnTransF.roundToInt()} °F\""
- [x] Trailer brake gain with − / +: greyed and says why (the truck's brake controller keeps it; nothing pretends to set it) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "const val BRAKE_GAIN_WHY ="
- [x] Coolant, oil pressure (or needs the OBD adapter), battery — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Text(needsObd(r.oilPsi, \"psi\")"
- [x] Speed huge, mph · gear · rpm · grade (from GPS altitude) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "grade?.let { \"grade \" + gradeWords(it) }"
- [x] Fuel · towing: %, ≈ miles at towing mpg (from the trip log's own towing trips), the mpg, the bar — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "fun towingMpg(trips: List<Trip>): Double?"
- [x] Fueling up · Tap at the pump — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 112.dp, end = 22.dp).width(250.dp)"
- [x] The map card: the next turn, the trailer it's set for (Towing ›), the maps app's name — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "tr?.let { \"Pulling ${it.name} · ${it.feet} ft\" } ?: \"No trailer picked · Towing ›\""
- [x] Now playing: art, song, artist, previous / play-pause / next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Controls(l.text, amber, 44.dp, 46.dp"
- [x] The status strip: doors and tailgate, codes, trip, lights (each opens its page) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"Doors & tailgate shut\""
- [x] Six one-tap buttons: Stock stereo, Maps, Music, Trailers, Trip, Settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Btn(606, 180, \"trailer\", \"Trailers\") { go(Page.Towing) }"

## L2 Calm (bar: Tab bar)
- [x] The day, outside and "all quiet" (or how many things to see) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "if (c.warnings.isEmpty()) \"all quiet\""
- [x] Settings (round) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "border(2.dp, l.text, CircleShape).clickable { openAllSettings(go) }"
- [x] One big speed, "miles an hour", in Drive · rpm — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Text(\"miles an hour\""
- [x] "Nothing needs you right now." or the first warning in red at the top — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "fun status(c: CalmIn): String = c.warnings.firstOrNull() ?: \"Nothing needs you right now.\""
- [x] Fuel: "62 %, about 214 miles left." with Fueling up (no tank size: a link to set it) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "!c.tankSet -> \"${c.fuelPct.roundToInt()} %. Set the tank size for miles left.\""
- [x] Stereo: "The truck's own screen, for radio and its settings." with Stock stereo, right before the road — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "line(624, \"Stereo\""
- [x] Road: the next turn in words with Maps — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "line(782, \"Road\""
- [x] Music: the song — artist, with previous, play/pause, next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "line(940, \"Music\""
- [x] Truck: "All good. Doors shut. Tires … psi. Battery … V." from what's read — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "if (allGood) bits += \"All good.\""
- [x] Cabin: both temperatures, the fan and where the air goes, with − / + — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "line(1256, \"Cabin\""
- [x] Today: miles, time, mpg, with Trip — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "line(1414, \"Today\""
- [x] "Only what matters, in words…" with Say warnings (opens Settings at the warnings) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "append(\"Only what matters, in words. A warning moves to the top in red and is read out if \")"

## L3 Co-pilot (bar: Split corners)
- [x] The two halves of the cab, ● Driver and ● Passenger, Settings in the middle — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Text(\"● PASSENGER\""
- [x] The speed ring, mph · gear · rpm — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "drawArc(blue, 135f, 270f * (it / 120.0).toFloat().coerceIn(0f, 1f)"
- [x] The live map with the next turn and the maps app (Stock stereo right before it) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "MapsCard(app, Modifier.at(24, 504, 552, 230)"
- [x] Fuel %, miles left, the bar, Fueling up — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 34.dp, end = 20.dp).width(220.dp)"
- [x] Your truck: tires in psi around the truck, doors, battery, codes — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "K(\"Your truck · tires psi\""
- [x] Trip: miles · mpg with the trip button — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Mb(\"trip\", false) { go(Page.Trip) }"
- [x] Your side: − temperature +, the fan, every air mode and rear defrost, lit from the truck — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "K(\"Your side\")"
- [x] The big album art, song, artist · player, progress with times, previous / play-pause / next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Box(Modifier.at(640, 84, 520, 520).clickable { openPlayerApp(ctx) })"
- [x] Up next from the player's own queue (or that the player doesn't share it) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Music.kt: "private fun upNext(c: MediaController): List<Pair<String, String>>"
- [x] Find on the way: Gas, Food, Truck stops, Rest areas, Search, sent to Google Maps — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "val FIND_ON_THE_WAY: List<Pair<String, String>> = listOf(\"Gas\" to \"gas station\", \"Food\" to \"restaurants\", \"Truck stops\" to \"truck stop\", \"Rest areas\" to \"rest area\")"
- [x] Passenger side: − temperature +, Sync, A/C, Recirculate, Stock stereo — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Mb(\"radio\", false, \"Stock stereo\") { openStock(ctx, stock) }"

## L4 Tiles (bar: Icon dock)
- [x] The date, CAN box (Truck data) and outside — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Text(\"● \" + (src ?: \"No truck data yet\")"
- [x] Speed and Fuel (ring, miles left, Fueling up) widgets across the top — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "FuelUpButton(app, Modifier.offset(166.dp, 116.dp).width(310.dp)"
- [x] The live Maps widget (Stock stereo right before it) with the next turn, and the Now playing widget with up next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "MapsCard(app, Modifier.fillMaxSize(), buttons = false, stockWidth = 140.dp)"
- [x] Climate, Tires psi, Doors, Battery small widgets — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"battery\" -> W(light, { go(Page.Truck) }, 26.dp)"
- [x] App icons with names: Trip · miles, Stock stereo, Codes · none, Settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"Codes · \" + when"
- [x] Pages you swipe, with the dots — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "androidx.compose.foundation.pager.HorizontalPager(pager, Modifier.at(0, 80, 1200, 1480))"
- [x] Hold any tile: move it, resize it, take it off, add one; Reset; Done saves (remembered) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "object TileEdit"
- [x] "Hold any tile to move it, resize it or add one · swipe for page 2" — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"Hold any tile to move it, resize it or add one · swipe for page"

## L5 Glass (bar: Glass)
- [x] The wallpaper (soft color pools, the mountain line) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "// the wallpaper: soft color pools and a mountain line"
- [x] Time and date, CAN box · outside, Settings pills — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Pill(Modifier.offset(24.dp, 24.dp))"
- [x] The 3D truck as the hero (the runtime-loaded model, drag to turn it) with its glow — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "TruckModel(app, r, \"side\", Modifier.at(150, 170, 860, 420))"
- [x] Speed, Doors shut, battery, codes, and the tires each side around it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Pill(Modifier.offset(760.dp, 540.dp), { go(Page.Truck) })"
- [x] Fuel with Fueling up; Trip with mpg and time — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 60.dp, end = 24.dp).width(220.dp)"
- [x] The live map (Stock stereo right before it), tap for full screen; now playing with controls — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "MapsCard(app, Modifier.at(24, 1112, 680, 300)"
- [x] The climate card: both temperatures with − / +, the fan, every air mode, rear defrost, recirculate, A/C, and Stock stereo — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "// the climate card: both temperatures, the fan, every air mode, A/C, recirculate, and the stock stereo"

## L6 Trail (bar: HVAC strip)
- [x] The contour lines — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "private fun topoPaths("
- [x] TRAIL, GPS fix · satellites (or waiting, or allow location), outside, Settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "\"GPS fix\" + (fix?.satellites?.takeIf { it > 0 }?.let { \" · $it satellites\" } ?: \"\")"
- [x] The compass turning with the heading, the point and degrees (heading from the stereo's GPS) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "fun compassPoint(deg: Double): String"
- [x] Speed, altitude in ft, grade from GPS altitude, the truck on the slope — hosts/android/truck/src/main/java/dev/hearthos/truck/data/MoreLooks.kt: "class GradeMeter("
- [x] Tires psi · doors from above — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "K(\"Tires psi · doors\")"
- [x] Fuel, miles left, battery, codes, Fueling up — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "FuelUpButton(app, Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp).width(250.dp)"
- [x] The terrain map (Stock stereo right before it) with the road and the maps app — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "MapsCard(app, Modifier.at(24, 996, 760, 330)"
- [x] The trip like an odometer: miles today, mpg · time, climbed ft, since fill-up, Reset trip — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "sinceFill?.let { \"since fill-up %,d mi\".format(it.roundToInt()) }"
- [x] Music with controls — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Controls(tx, acc, 40.dp, 20.dp)"
- [x] Stock stereo, Maps, Music, Trip, Settings buttons — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/NewLayouts.kt: "Tb(24, \"radio\", \"Stock stereo\") { openStock(ctx, stock) }"

## B1 Hard keys (250)
- [x] Raised keys with a light that shows what's on: Home, Back, Open apps · Stock, Maps, Music — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "HardKey(1030, 20, 140, false, \"music\", \"Music\""
- [x] Driver ‹ 72° ›, Fan ‹ 3 ›, Mode, Defrost, Passenger ‹ 74 › (arrows repeat while held; the number opens the climate) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "WideKey(930, 132, 250, ctl.passenger, null, \"Passenger\""
- [x] The volume knob you turn with a finger (a step every 18°), VOL in it, tap to mute — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "while (acc >= 18f) { ctl.volStep(1); acc -= 18f }"
- [x] The clock in the knob; tap it for the time and date — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "background(Color(0xFF0B0C0D)).clickable { ask(\"date\") }"
- [x] Turning it shows VOL with its level — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "private fun VolPanel(ctl: BarCtl, m: Modifier)"
- [x] Hold a key to see what it does (Home held opens the Chevy screen instead; the owner, Dec 12) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "tapHold(onClick) { if (hold != null) hold() else ask(\"hint:$label: $hint\") }"
- [x] In any accent (the LED and lit key in the look's color) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "background(if (lit) l.accent else Color(0xFF4A4D52))"

## B2 Tab bar (180)
- [x] The thin status line: clock, outside, the fan, air and A/C, volume − / + — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "\" · A/C \" + when (ctl.climate?.ac)"
- [x] Seven tabs: Back, Home, Stock, Maps, Music, Climate (both temperatures), Open apps (how many are open) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "tab(ctl.here == \"apps\", \"Open apps\", ctl.recents)"
- [x] Tap Climate: the whole climate panel slides up (temperatures and fan with − / +, Face, Face + feet, Feet, Feet + windshield, Defrost, Rear defrost, A/C, Recirculate, Sync) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "private fun ClimatePanel(ctl: BarCtl, style: BarStyle, m: Modifier)"
- [x] Night (dark paper) and any accent — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "fun Look.asDark(): Look"

## B3 Split corners (150)
- [x] Two floating pieces; left: Back, a big Home, Apps, Stock, Maps, Music — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "fun CornersBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit)"
- [x] Right: both temperatures and the fan in one button (tap for the climate), volume, the clock and day — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "Text(clock(t, \"EEE\"), color = dim, fontSize = 15.sp)"
- [x] Apps tapped: Open apps · N with each app, tap to switch, Close all (says why with a button when Shizuku is off) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "private fun OpenAppsPanel(ctl: BarCtl, m: Modifier, close: () -> Unit)"

## B4 Icon dock (170)
- [x] The floating dock: Back, Home, Open apps, then app tiles Stock stereo, Google Maps, Music, Climate (both temperatures), volume and the clock — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "tile(\"climate\", \"Climate\""
- [x] A dot under an app that's open — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "if (open) Box(Modifier.align(Alignment.BottomCenter).offset(y = 11.dp).size(8.dp)"
- [x] Press: the icon grows and shows its name — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "// the pressed app's name over it"
- [x] Hold Music for the mini player — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "hold = { ask(\"player\") }"
- [x] Night and light wallpapers (dark glass at night) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "val glass = if (l.light) Color.White.copy(alpha = 0.28f) else Color(0x8C0A0A14)"

## B5 Glass (170)
- [x] Frosted, floating: Back, Home, Open apps — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "fun GlassBar(ctl: BarCtl, panel: String?, ask: (String?) -> Unit)"
- [x] What's playing in the bar (tap for the player, its button pauses) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "clickable(enabled = n != null) { Music.playPause() }"
- [x] Stock stereo and Maps, both temperatures and the fan, volume, the clock — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "gb(\"radio\", false, click = ctl.stock)"
- [x] The player from the bar: art, song, the players (Spotify, Phone, Radio: the stereo's own), progress with times, controls — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "// the players with a session now: tap one to show and control it"

## B6 HVAC strip (230)
- [x] The temperatures big at each end with ▲ ▼ (and swipe them; tap for the climate) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "modifier = Modifier.tempGesture({ ask(\"climate\") }, { ctl.press(up) }, { ctl.press(down) })"
- [x] Row one: Home, Back, Apps, Stock, Maps, Music and the clock — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "hn(\"radio\", \"Stock\", false, click = ctl.stock)"
- [x] Row two: fan − / +, Mode, A/C, Recirc, Rear, Front, volume — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "hc(\"defrost\", \"Front\", ctl.lit(ClimateKey.FrontDefrost), false) { ctl.defrost() }"
- [x] Mode tapped: Face, Face + feet, Feet, Feet + windshield, Windshield, the one on lit — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "private fun ModePanel(ctl: BarCtl, m: Modifier, close: () -> Unit)"

## S Settings › Look
- [x] Settings › Look, Look, the line under it, Done (back to Settings at Look) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Text(\"Settings › Look\""
- [x] Layout · 16 · tap to use · hold for a bigger preview, with All / New / Night-friendly — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "tap to use · hold for a bigger preview"
- [x] All 16 layouts as real pictures, NEW on the six, the one in use ticked — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "if (lay.isNew) Text(\"NEW\""
- [x] Hold a picture: bigger, with Use it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "// hold a picture: the layout bigger, with Use it"
- [x] Bar · 12 · replaces the stereo's own two bars, each a real picture with its name and line — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "replaces the stereo's own two bars"
- [x] Eight accents and Your own… (the color editor), and the line saying which is in use — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/StylePage.kt: "Text(\"Your own…\""
- [x] Background: Dark / Light / Day & night (a light layout drawn dark after sunset) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "fun pageLook(colors: String, layout: Layout, bg: dev.hearthos.truck.data.BgMode, night: Boolean): Look"
- [x] Text: A / A+ / A++ (every page's words that much bigger) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "// Settings › Look › Text (A, A+, A++): every page's words that much bigger"
- [x] The chosen bar along the bottom of the page — hosts/android/truck/src/main/java/dev/hearthos/truck/MainActivity.kt: "dev.hearthos.truck.ui.bar.BarFrame(barStyle, ctl) { body() }"
- [x] Every choice remembered and never changed by itself (layout, bar, colors, background, text, tiles) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "background = j.optString(\"background\", d.background), textSize = j.optString(\"textSize\", d.textSize), tiles = j.optString(\"tiles\", d.tiles),"
