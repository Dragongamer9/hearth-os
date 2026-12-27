# The new Hearth look

The owner, Dec 25, 2026, 10:09 PM, on the soft version: "Looks good but needs to be more I. Our style tho", which became these ten
boards; 10:21 PM, asked whether the pictures look right and whether to build in this order (the new Hearth look second): "Looks good".
Their sources: hearth-workspace `hearth/mockups/2026-12-25-mantel-rise` (Hearth1-10). A theme you pick in Settings › Personalization ›
Themes: nobody's desktop changes by itself. It is built from the same parts as the Android style (android-style.md), drawn in Hearth's
own shapes: the arch and the flame, glass with a lit rim, the lit line along the bar.

Mockups: mantel-rise/hearth-1-desktop.webp, mantel-rise/hearth-2-dashboard.webp, mantel-rise/hearth-3-swells.webp, mantel-rise/hearth-4-colors.webp, mantel-rise/hearth-5-routines.webp, mantel-rise/hearth-6-draw.webp, mantel-rise/hearth-7-lock.webp, mantel-rise/hearth-8-lock-dark.webp, mantel-rise/hearth-9-side-panel.webp, mantel-rise/hearth-10-look-settings.webp
Release: later

## 1. The desktop (hearth-1-desktop)
- [x] The bar along the bottom: the flame in its arch, your apps with a mark under the open ones and the one in front lit, the clock with the day and the weather in the middle, what's playing, Game Mode, Wi-Fi, sound and battery together, how many notifications — hosts/linux/desktop/shell/RiseBar.qml: "how many notifications wait"
- [x] Widgets down both sides: the weather with three days, a clock, the 3D printer, the day with what's next, music, your devices — hosts/linux/desktop/shell/RiseFace.qml: "Your devices"
- [ ] Windows of glass in the wallpaper's colors with round corners and round window buttons
- [ ] Hearth Files: the side list, search, folders as cards, Recent

## 2. The dashboard (hearth-2-dashboard)
- [x] The bar's lit line rises round the clock and becomes the dashboard, one piece with the bar — hosts/linux/desktop/shell/RiseBar.qml: "Hearth's lit line"
- [x] Edit, restart, settings and power — hosts/linux/desktop/shell/RiseDash.qml: "\"Edit the bar\""
- [x] Your phone with its battery, headphones with theirs — hosts/linux/desktop/shell/RiseDash.qml: "\"No headphones\""
- [x] The clock: two rows of digits over a fire in a fireplace — hosts/linux/desktop/shell/RiseClock.qml: "id: fireplace"
- [x] Music with its cover, how far it is, pause and next — hosts/linux/desktop/shell/RiseDash.qml: "\"The next song\""
- [x] Volume and brightness sliders — hosts/linux/desktop/shell/RiseSlider.qml: "put(m.x)"
- [x] The weather, and Today and Tomorrow with a button to add — hosts/linux/desktop/shell/RiseDash.qml: "\"Add a plan\""
- [x] CPU, memory, drive and graphics: four little fireplaces that burn higher the harder it works — hosts/linux/desktop/shell/RiseMeter.qml: "can't be read"
- [x] Opens when you point at the clock, or with Super+D; closes by itself — hosts/linux/desktop/shell/RiseBar.qml: "bar.byPoint = true; bar.open = true"

## 3. The bar swells for what matters (hearth-3-swells)
- [x] A new song, 4 seconds — hosts/linux/desktop/shell/RiseBar.qml: "bar.swellFor(\"song\")"
- [x] Volume and brightness, while you change them — hosts/linux/desktop/shell/RiseBar.qml: "function brightnessSaid"
- [x] A timer until it ends, with +1 min and Pause — hosts/linux/desktop/shell/RiseSwell.qml: "\"+1 min\""
- [x] A 3D print or a download, while it runs — hosts/linux/desktop/shell/RiseBar.qml: "live.printing ?"
- [x] Headphones connect, 4 seconds, with their battery — hosts/linux/desktop/shell/RiseBar.qml: "bar.swellFor(\"headphones\""
- [x] The charger goes in, 4 seconds, with how long until it's full — hosts/linux/desktop/shell/RiseSwell.qml: "\"Full in \""
- [x] It stays put in a full-screen game or with Quiet on, and you choose what makes it swell — hosts/linux/desktop/shell/RiseLook.qml: "\"The bar swells for\""

## 4. Colors from your wallpaper (hearth-4-colors)
- [x] Every color of the desktop worked out from the wallpaper: the four examples (dusk, clear morning, pines, heather) look as drawn — hosts/linux/desktop/shell/rise.js: "\"rise-heather\": \"heather\""
- [ ] Hearth's apps take the same colors

## 5. Routines (hearth-5-routines)
- [x] The list: each with its switch, what it does and when it last ran, Yours and Ideas — hosts/linux/desktop/shell/RoutinesWindow.qml: "RT.foot("
- [x] How many are ready, and What happened — hosts/linux/desktop/shell/RoutinesWindow.qml: "routines are ready"
- [x] New routine: When, Then with steps, Add a step — hosts/linux/desktop/shell/RoutinesWindow.qml: "Add a step"
- [x] Put it back after, Try it, Save — hosts/linux/desktop/shell/Routines.qml: "function end(r)"
- [x] Say it: a routine from a sentence — hosts/linux/desktop/shell/rise-routines.js: "function parse("
- [ ] Routines has its own section under Hearth in Settings, found by search

## 6. Draw on the screen (hearth-6-draw)
- [x] Pen, arrow, box, spotlight, zoom and eraser over whatever is on the screen — hosts/linux/desktop/shell/rise-draw.js: "name: \"Spotlight\""
- [x] Four colors, undo, a picture of it, close — hosts/linux/desktop/shell/RiseDrawTools.qml: "\"Save a picture of it\""
- [x] The bar swells to hold the tools — hosts/linux/desktop/shell/RiseBar.qml: "\"RiseDrawTools.qml\""

## 7. The lock screen (hearth-7-lock)
- [x] The clock and the day in two cards, the date and weather, what's printing and how many are waiting — hosts/linux/desktop/shell/RiseLock.qml: "\" waiting\""
- [x] What's playing at the top with pause and next — hosts/linux/desktop/shell/RiseLock.qml: "only steers the music"
- [x] The strip at the bottom: battery, the next alarm, the password as shapes, unlock, Game Mode, sleep, power — hosts/linux/desktop/shell/RiseStrip.qml: "next-alarm"

## 8. The lock screen, staying on (hearth-8-lock-dark)
- [x] A black, dim version that stays on, moves a little so nothing burns in, and wakes with any key — hosts/linux/desktop/shell/RiseLock.qml: "\"Touch any key\""

## 9. The side panel (hearth-9-side-panel)
- [x] Ithil: ask or tell it what to do, with cards and buttons in its answers (needs testing on a device) — hosts/linux/desktop/shell/SideIthil.qml: "Ask, or tell it what to do"
- [x] Translate: from and to, from the clipboard, by voice, Copy and Listen, and what's on the screen (needs testing on a device) — hosts/linux/desktop/shell/SideTranslate.qml: "Draw a box around it"
- [x] Phone: its battery, notifications, files, its live screen, sound and mic, answer a message (needs testing on a device) — hosts/linux/desktop/shell/SidePhone.qml: "Click and type right on it"

## 10. Settings, Look (hearth-10-look-settings)
- [x] The real desktop in the page, changing as you change it — hosts/linux/desktop/shell/RisePreview.qml: "The real desktop in Look"
- [x] Its list: Colors, Bar and dashboard, Wallpaper, Widgets, Lock screen, Icons and fonts, Sounds — hosts/linux/desktop/shell/RiseLook.qml: "\"Icons and fonts\""
- [x] Colors follow your wallpaper, with its switch — hosts/linux/desktop/shell/RiseLook.qml: "function follow(v)"
- [x] Point at it, Press it, Super+D only — hosts/linux/desktop/shell/RiseLook.qml: "\"Super+D only\""
- [x] Bar height, roundness, what's in it with Edit with Blocks — hosts/linux/desktop/shell/RiseLook.qml: "\"Edit with Blocks\""

## The whole of it
- [x] A theme on the Themes page with its picture — hosts/linux/desktop/shell/SetThemes.qml: "images/themes/"
- [x] Hearth's own app icons, and the site's type (Anybody and Figtree, OFL) with its license — hosts/linux/desktop/shell/rise-icons.js: "hearth-files"
- [x] The fires are still with Reduce motion on, and nothing is drawn at rest that can't be seen — hosts/linux/desktop/shell/RiseFlame.qml: "!Theme.still"
- [ ] Every Hearth app in the same look
