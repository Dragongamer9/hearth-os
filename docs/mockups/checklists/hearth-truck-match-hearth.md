# Hearth Truck matched to Hearth (approved Dec 24, 2026)

The owner, Dec 24: "Also i want to make Hearth truck more inline with Hearth its self", then "looks good", "Build both,
start on Arcade" and, for the 16 layouts it had, "Keep them, restyled to match". Sources: hearth-workspace
hearth/mockups/2026-12-24-truck-tv-match-hearth.

Mockups: hearth-truck-match-hearth/TruckArcade1.jpg, hearth-truck-match-hearth/TruckArcade2.jpg, hearth-truck-match-hearth/TruckArcade3.jpg, hearth-truck-match-hearth/TruckGlass1.jpg, hearth-truck-match-hearth/TruckGlass2.jpg, hearth-truck-match-hearth/TruckGlass3.jpg
Release: next

Everything here needs testing on a device (the truck).

## Both looks
- [x] Arcade: black, cut corners, the cyan to pink edge, slanted light behind, Chakra Petch — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/HearthLooks.kt: "\"arcade\", \"Arcade\""
- [x] Glass: see-through panels over color, Inter, the warm accent — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/HearthLooks.kt: "\"hearthglass\", \"Glass (Hearth)\""
- [x] Solid, the third choice in Settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/HearthLooks.kt: "\"hearthsolid\", \"Solid\""
- [x] Every one of the 16 older layouts is kept and drawn in the look picked — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Theme.kt: "HearthLook.of(hearth).palette ?: layout.palette"
- [x] Arcade is what comes up, once, with one tap back to how it was — hosts/android/truck/src/main/java/dev/hearthos/truck/data/Settings.kt: "fun TruckSettings.movedToHearth()"
- [x] Hearth's own icons, the same drawings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/HearthIcons.kt: "\"h-flame\" to"

## Home (TruckArcade1, TruckGlass1)
- [x] Top line: the page, the date, outside temperature, Hearth Link, Wi-Fi — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "fun HearthTop("
- [x] The live map card with the next turn on it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "TurnArrow(t.left()"
- [x] Stereo, Maps, Music switch at the bottom of the card — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "private fun CardSwitch("
- [x] Speed ring with mph, the gear and rpm — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "fun HearthRing("
- [x] The truck from above — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "TruckModel(app, r, \"top\""
- [x] Fuel with miles left, coolant, transmission, oil pressure, battery, each with its bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "GaugeRow(\"h-battery\", \"Battery\""
- [x] Three states: the tire, the doors, the codes — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "StateChip(\"h-tire\""
- [x] Eight tiles: Your truck, Trip and fuel, Towing, Theater, Play a PC, Talk to Claude, Hearth Store, Recordings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/boards/HearthBoard.kt: "Tile4(\"h-camera\", \"Recordings\""

## Hearth's bar
- [x] The pink flame corner and the lit line stepping up round the place you are on (Arcade) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/HearthBar.kt: "DrawScope.arcadeEdge("
- [x] The floating panel with the round flame (Glass, Solid) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/HearthBar.kt: ".clip(CircleShape).background(l.onBrush())"
- [x] Home, Back, Apps, Search, Quick and the clock — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/HearthBar.kt: "enum class HearthPlace("
- [x] Driver and Passenger with − and +, Defrost, Air, Fan with − and +, A/C — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/HearthBar.kt: "Temp(ctl, ctl.passenger, \"Passenger\""

## Search and quick settings (TruckArcade2, TruckGlass2)
- [x] Search box: apps, places, music and settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "\"Apps, places, music and settings\""
- [x] All settings — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "HearthButton(\"All settings\", \"h-settings\")"
- [x] Nine tiles: Internet, Bluetooth, Hearth Link, Darker at night, Quiet, Say warnings, Stereo's bars, Fueling up, Dark — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "QTile(\"h-contrast\", \"Dark\""
- [x] Volume — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "HearthSlide(\"h-volume\""
- [x] Brightness — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "HearthSlide(\"h-sun\""
- [x] What's playing: art, title, artist, last, pause, next — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "private fun NowPlayingCard("
- [x] Notifications with Clear all — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "HearthButton(\"Clear all\")"
- [x] A low tire, with Show — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "fun warningNotices("
- [x] A Hearth Truck update, with Later (it installs when you tap it: Android asks each time, so it can't install by itself when you park) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "\"Hearth Truck update\""
- [x] A 3D print on your PC's printer, with Watch — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthQuick.kt: "private fun WatchPrint("

## Settings (TruckArcade3, TruckGlass3)
- [x] Find a setting — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "\"Find a setting\""
- [x] The PC's sections down the side: System to Updates — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "enum class Sec("
- [x] Hearth's own under Hearth: Truck & gauges, Stereo and bars, Theater, Remote play, Your devices, AI and Claude, Hearth Store, Help & logs — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "Truck(\"h-truck\", \"Truck & gauges\""
- [x] Personalization: Follow my PC — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "HearthRow(\"h-link\", \"Follow my PC\""
- [x] Look: Arcade, Glass, Solid as pictures — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "private fun LookPicture("
- [x] Accent: the six colors — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "val HEARTH_ACCENTS"
- [x] Darker at night — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "\"Darker at night\", \"After sunset where the truck is\""
- [x] Home layout and Bottom bar — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "HearthRow(\"h-stereo\", \"Bottom bar\""
- [x] Text size — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "private fun TextSizeRow("
- [x] Wallpaper — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/HearthSettings.kt: "HearthRow(\"h-photos\", \"Wallpaper\""
