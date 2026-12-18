# Hearth Truck: switch between Stereo, Maps and Music (approved Dec 12, 2026: A, B and C)

The owner, Dec 12, 2026 (10:09 am): "Also need an easier way to switch between the stock stereo and the maps and the
music."; (10:22 am) of the four boards: "A, B, and C i like make a switch for them in setting" (D isn't chosen).
Hearth Truck (hosts/android/truck): each way has its own switch in Settings › Look, on together if he likes. Sources:
hearth-workspace hearth-truck/mockups/2026-12-12-quick-switch (make.py). Values on the boards are examples; the Stereo
card is a stand-in for the live Chevy Console screen.

Mockups: hearth-truck-quick-switch/a-switch-on-the-bar.jpg, hearth-truck-quick-switch/b-swipe-pages.jpg, hearth-truck-quick-switch/c-swap-key.jpg
Release: next

Everything here still needs testing on the stereo. CI's pictures (tools/pictures.sh, new-quick-*) lie beside the boards
on the branch ci/truck-shots-<branch>.

## Settings › Look
- [x] A section "Switch between Stereo, Maps and Music" in Settings › Look — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickSwitchSettings.kt: "Text(\"Switch between Stereo, Maps and Music\", color = l.text"
- [x] Three switches (A, B, C), on together if he likes — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickSwitchSettings.kt: "BigSwitch(on) { v ->"
- [x] Each switch with its own small picture — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickSwitchSettings.kt: "QuickPreview(c.letter, l)"
- [x] Each remembered (saved the safe way) and never changed by itself; A on, B and C off when it comes — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "val quickBar: Boolean = true,"
- [x] Settings › Other apps and our bar names them and opens Look at the section — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "Row2(\"Switch between Stereo, Maps and Music\", spot = \"quick-switch\""
- [x] Settings › Other apps and our bar: its own on/off switch for each of A, B and C (the same saved setting as Look's) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Settings.kt: "Toggle(quickOn(s, c.letter)) { v -> set(quickChange(c.letter, v)) }"
- [x] Without Shizuku: plain words and a Start Shizuku button — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/QuickSwitchSettings.kt: "else -> ChipButton(\"Start Shizuku\", prime = true)"

## Board A · a three-way switch on our bar
- [x] Stereo | Maps | Music, the one showing lit — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "background(if (on) l.accent else Color.Transparent)"
- [x] One bar: a raised tab in the middle of the bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "Box(dim) { WithRaisedSwitch(ctl) { OneBar(ctl) } }"
- [x] One bar: Stock moves into it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "else if (!ctl.quick.bar) BarKey(\"radio\", \"Stock\""
- [x] Each part about 1.6 in. wide (200 units), fine with gloves — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "fun RaisedSwitch(ctl: BarCtl, seg: Dp = 200.dp, h: Dp = 76.dp"
- [x] On the home screen a tap changes the top card — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickGo.kt: "QuickSwitch.askCard(a)\n                app.quick.shown(a)"
- [x] Over a full-screen app a tap brings that one up full screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "pick = { a -> QuickGo.overApps(app, a) }"
- [x] Over a full-screen app the one in front is lit (checked live with Shizuku) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "showing = qFront"
- [x] Side bar: three tall keys at the top of the rail, the one showing lit — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "Modifier.size(118.dp, 112.dp).clip(RoundedCornerShape(12.dp)).background(if (on) l.accent"
- [x] Side bar on the left or the right: the keys are inside the rail, so they follow it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "if (ctl.quick.bar) dev.hearthos.truck.data.QApp.entries.forEach { a ->"
- [x] Hard keys: the first three keys — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "val navSide = if (sw) 1 else 0"
- [x] Hard keys: a light under the one showing — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: ".offset((x(appSide, i) + w(appSide) / 2 - 22).dp, 118.dp)"
- [x] Icon dock: three icons right after Home, the one showing lit — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "if (!qa) own else if (ctl.showing == a) listOf(l.accent, l.accent)"
- [x] Icon dock: dots mark the open ones — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "if (open) Box(Modifier.align(Alignment.BottomCenter).offset(y = 11.dp)"
- [x] Glass: the switch sits beside what's playing — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "// the quick switch's A: Stereo | Maps | Music beside what's playing (the board)"
- [x] Curved: the switch on the flat part beside the raised Home — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "if (ctl.quick.bar) Box(Modifier.offset(14.dp, 0.dp)) { RaisedSwitch(ctl, seg = 130.dp"
- [x] Knobs: the raised tab over the bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "WithRaisedSwitch(ctl, lift = 70.dp) { KnobsBar(ctl)"
- [x] Pill: the switch beside the climate tab — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "RaisedSwitch(ctl, seg = 96.dp, h = 62.dp, stacked = true"
- [x] Slim: the raised tab over the bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "WithRaisedSwitch(ctl, lift = 70.dp) { SlimBar(ctl) }"
- [x] Tab bar, Split corners, HVAC strip: their Stereo, Maps and Music keys are the switch, the one showing lit — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/NewBars.kt: "hn(a.icon, if (a == dev.hearthos.truck.data.QApp.Stereo) stereoName(ctl) else a.label, ctl.quick.bar && ctl.showing == a"
- [x] Without Shizuku: Stereo and Maps get the small "opens full screen" mark — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "if (a in ctl.marks) FullMark(c, 18.dp"
- [x] Without Shizuku: a tap opens them full screen (the bar stays); Music still plays in the card — hosts/android/truck/src/main/java/dev/hearthos/truck/data/QuickSwitch.kt: "target == QApp.Music || shizuku -> QRoute.Card"
- [x] Without Shizuku: the card says it needs Shizuku, with Open Maps full screen and Start Shizuku — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Parts.kt: "\"$mapsName needs Shizuku to sit inside Hearth Truck\""

## Board B · big pages with peeks
- [x] The next and last one peek in at the card's edges (‹ › , the icon, the name up the edge) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/QuickPages.kt: "Icon(if (right) \"chr\" else \"chl\", l.soft, 30.dp)"
- [x] Tap a peek — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/QuickPages.kt: ".clickable { go(a) }"
- [x] Swipe in from an edge; a swipe in the middle still pans the map — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/QuickPages.kt: "detectHorizontalDragGestures { c, dx -> if ((right && dx < -8f) || (!right && dx > 8f))"
- [x] The dots become three named tabs, the one showing filled — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "if (pages) NamedTabs(pager, emptySet(), dots)"
- [x] Expand turns them into full pages — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/QuickPages.kt: "Text(if (expanded) \"Shrink\" else \"Expand\""
- [x] Full pages: a slim gauge strip on top (speed, fuel, coolant, battery, warnings) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "GaugeStrip(b, Modifier.at(20, 14, 1160, 80))"
- [x] Full pages: the page fills the screen down to the bar, peeks either side, the tabs under it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/Drive.kt: "TopCard(app, Modifier.at(20, 108, 1160, 1550)"
- [x] Side bar: the same card and tabs, a little narrower; the peeks inside the card never touch the rail — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/QuickPages.kt: "/** B: the one before and after peeking in at the card's edges, inside the card (so they never touch a side rail). */"
- [x] Over a full-screen app: a pull tab on each edge naming the next one; tap it or pull it in — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "detectDragGestures { _, d -> if ((right && d.x < -10) || (!right && d.x > 10)) go() }"
- [x] Without Shizuku: the Maps page shows Open Maps full screen; once it's open the edge tabs lead to Stereo and Music — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "if (opts.pages && to != null) PullTab(to, right)"

## Board C · one Swap key
- [x] The Swap key on every bar, saying where a tap goes ("Swap to Stereo") — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "Text(\"Swap to\", color = color.copy(alpha = 0.75f)"
- [x] Tap: back to the last one used, like a channel flip — hosts/android/truck/src/main/java/dev/hearthos/truck/data/QuickSwitch.kt: "last != null && last != current -> last"
- [x] The last one is remembered (also after a restart) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/QuickSwitch.kt: "File(dir, \"quick-switch.json\")"
- [x] Hold: three big wedges come up (Stock stereo, Maps, Music) around a hub that says let go — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "Text(\"let go\", color = l.soft, fontSize = 20.sp)"
- [x] Slide onto one and let go, or tap one — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "lastHover?.let { a -> QuickSwitch.wedges.value = false; ctl.pick(a) }"
- [x] One bar: Swap right after Home — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "if (ctl.quick.swap) SwapKey(ctl, 90.dp, 118.dp"
- [x] Slim: Swap stays on the slim strip while driving (and among the keys when it opens up) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "if (ctl.quick.swap) SwapKey(ctl, 140.dp, 76.dp, orange"
- [x] Side bar: Swap is the top key of the rail; the wedges open from the middle of the screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bars.kt: "if (ctl.quick.swap) SwapKey(ctl, 118.dp, 96.dp, l.accent"
- [x] Over full-screen Maps, Swap brings the Chevy screen up full screen and the next tap brings Maps back — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "swap = { QuickGo.overApps(app, qSwapTo) }"
- [x] Over a full-screen app, holding Swap brings up the wedges over the whole screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/OverlayBar.kt: "fun showWedges(app: TruckApp)"
- [x] Without Shizuku: the wedges say "opens full screen" under Stereo and Maps; picking one opens it full screen — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/QuickParts.kt: "if (a in marks) Text(\"opens full screen\""
- [x] Steering wheel keys: only an idea, not built (noted; nothing listens to the wheel and the stereo isn't touched) — hosts/android/truck/src/main/java/dev/hearthos/truck/data/QuickSwitch.kt: "Idea for later (not built): the steering wheel's star / Source key doing what Swap does."
