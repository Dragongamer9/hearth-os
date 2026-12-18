# Mantel in glass, and Mantel's look refreshed (approved Dec 8, 2026)

The owner, Dec 8: "Want to make a glassviarient of mantel, exactly like apples glass also want to update the way mantel
looks as well so make me some mockups"; on seeing the 12 boards: "Both that looks damn good, all apps get the look as
well correct". Sources: hearth-workspace `hearth/mockups/2026-12-08-mantel-glass`. This is Hearth's own glass (the
material: see-through, blurred, light on the rim, round floating controls), never a copy of Apple's icons, shapes,
layouts or wallpapers. Three looks the person picks between: Glass, Mantel (refreshed) and Solid. Ships as Mantel and
app updates in the Hearth Store (red flag 14). Glass is measured on the ROG Ally and the laptop before it's called
done, and may never make a PC lag (red flags 2 and 19): a PC too slow to blur uses Solid by itself, says so, and the
person can switch back (red flag 9).

**The material is Apple's Liquid Glass** (the owner, Dec 12, 2026, 5:50 am: "that's what we want to recreate, is
liquid glass"; 5:51 am: "and that liquid glass will be every part and every app"). The boards' layouts still stand;
wherever a board's frosted, milky look differs, Liquid Glass wins: mostly clear (a 4-10 % veil), the wallpaper behind
sharp and bent at the thick rim (lensing), a specular rim (bright top-left, fainter bottom-right), colour from what's
behind, concentric corners, controls floating as their own layer. One shared material: Mantel's GlassPane.qml (and
one in hosts/hearth-ui for the Rust apps). App windows can't see the desktop behind them without the compositor
(labwc has no blur), so their bodies stay mostly solid until that's solved.

Mockups: mantel-glass/glass-01-desk.jpg, mantel-glass/glass-02-menu.jpg, mantel-glass/glass-03-quick.jpg, mantel-glass/glass-04-window.jpg, mantel-glass/glass-05-light.jpg, mantel-glass/glass-06-lock.jpg, mantel-glass/glass-07-game.jpg, mantel-glass/glass-08-solid.jpg, mantel-glass/glass-09-ghome.jpg, mantel-glass/glass-10-rdesk.jpg, mantel-glass/glass-11-rhome.jpg, mantel-glass/glass-12-rmenu.jpg
Release: next

## The glass itself (every glass board)
- [ ] A glass surface blurs what's behind it and makes its colours richer (now Liquid Glass: clear, the wallpaper sharp behind it and bent at the rim — GlassPane.qml; open until the owner has seen it)
- [x] Light on the rim: a bright top edge, a faint bottom edge, a soft glow inside — hosts/linux/desktop/shell/shaders/glass.frag: "the specular rim: bright where the edge faces the top-left light"
- [x] Clear glass (less blur, brighter) for small controls: buttons, the search box, the selected row — hosts/linux/desktop/shell/Theme.qml: "in the Glass look it is clear glass"
- [x] Ember glass for the one main action and for switches that are on — hosts/linux/desktop/shell/SetSwitch.qml: "a switch that is on is ember glass"
- [x] Round shapes: big corners on windows and panels, full pills for bars and buttons — hosts/linux/desktop/theme/palettes.json: "\"corners\": 99"
- [x] A soft shadow under every glass surface — hosts/linux/desktop/shell/Frame.qml: "A soft shadow under every glass surface"

## 1 desk: the desktop in glass
- [x] A floating glass bar, centred, pill-shaped: the Hearth button, a divider, the pinned apps with a dot under the open ones, a divider, the tray and the clock with the date — hosts/linux/desktop/shell/Islands.qml: "a hairline between the Hearth button and the apps, on the one pill"
- [x] App icons as rounded squares with their own colour and a lit top edge — hosts/linux/desktop/shell/AppIcons.qml: "Hearth's own apps as white glyphs on a tile of their own colour"
- [x] Windows are glass: title on the left, Mantel's own minimize, maximize and close in a glass pill on the right — hosts/linux/desktop/theme/hearth-theme: "so the three read as one glass pill"
- [x] Hearth Files in glass: the search pill, the side list with the selected row as clear glass, the folders as coloured tiles — hosts/linux/desktop/shell/FileManager.qml: "lit from the top, like the board's folder tiles"
- [ ] A second window (Notes) with an ember glass button (Hearth's own Notes app in glass, with Ask the Helper: comes with board 4's "every Hearth app follows the chosen look"; Dec 11: a stand-in Notes window inside Mantel that only pictures could open was taken out)
- [x] A glass clock and weather card, top right (time, day and date, weather, temperature in °F) — hosts/linux/desktop/shell/DeskClock.qml: "a glass card at the top right"

## 2 menu: the Hearth menu
- [x] One sheet of glass above the bar — hosts/linux/desktop/shell/MenuCentred.qml: "Glass (board 2): one see-through sheet"
- [x] The search pill: "Search apps, files, settings and the web" — hosts/linux/desktop/shell/MenuSearch.qml: "Search the web for"
- [x] Pinned: two rows of six apps with names; "All apps ›" — hosts/linux/desktop/shell/MenuCentred.qml: "ember: st.glass   // board 2: the ember \"All apps ›\""
- [x] Jump back in: four glass cards (what it is, and when) — hosts/linux/desktop/shell/Launcher.qml: "A row's line with when you had it last"
- [x] The person at the bottom (picture, name, PC name) with lock and power as round glass buttons — hosts/linux/desktop/shell/MenuCentred.qml: "cat /etc/hostname"

## 3 quick: quick settings and notifications
- [x] Six round glass switches with a name and a state under each: Wi-Fi, Bluetooth, Hearth Link, Game Mode, Night light, Quiet; ember when on — hosts/linux/desktop/shell/QuickAccess.qml: "color: rs.st.lit ? Theme.emberFill"
- [x] Thick glass sliders for volume and brightness, the icon inside the slider — hosts/linux/desktop/shell/QuickAccess.qml: "gradient: Gradient { GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.94) }"
- [x] What's playing: picture, title, where from, back / pause / next (not in the CI pictures: nothing plays there) — hosts/linux/desktop/shell/QuickAccess.qml: "Loader { id: mediaSrc; source: \"QuickMedia.qml\""
- [x] Battery with time left; "All settings" (the battery only on a PC with one; CI has none) — hosts/linux/desktop/shell/QuickAccess.qml: "label: \"All settings\""
- [x] Notifications as glass cards stacked above: the app, when, the words — hosts/linux/desktop/shell/QuickAccess.qml: "your newest notifications as glass cards stacked above the panel"

## 4 window: an app in glass (Settings › Personalization › Look)
- [ ] The app's side list floats as its own glass panel; the selected section is ember glass
- [ ] "Find a setting" as a glass pill in the title bar
- [ ] Three looks to pick, each with a small picture: Glass ("See-through, light on the rim"), Mantel ("The dark surfaces, refreshed"), Solid ("No see-through at all"); the chosen one ringed in ember
- [ ] "How clear the glass is" slider
- [ ] "Tint the glass with your accent" switch
- [ ] "Turn glass off on battery" switch
- [ ] "Reduce see-through (Accessibility)" link
- [ ] The line: "On a PC too slow to blur smoothly, Mantel uses Solid by itself and tells you; you can switch back."
- [ ] Every Hearth app follows the chosen look (the owner: "all apps get the look as well")

## 5 light: on a bright wallpaper
- [ ] The glass turns pale and the words turn dark by themselves
- [ ] Still readable on any wallpaper (checked on a dark one, a bright one and a busy one)
- [ ] A "Your PCs" glass card: each PC and whether it's on, asleep or this one

## 6 lock: the lock screen
- [ ] The day and date, and a very large clock cut from glass
- [ ] Notifications as glass chips under it
- [ ] One glass pill at the bottom: the person's picture, name and an ember "Sign in"
- [ ] "Press Ⓐ, Enter, or tap"

## 7 game: with a controller
- [ ] The background is the focused game's own art, blurred
- [ ] A glass pill of sections (Home, Library, Store, Remote Play, Settings), the current one ember
- [ ] A glass pill with Wi-Fi, battery and the time
- [ ] "Continue": the game's name large, ember "Play", "Fix it" (Hearth Helper), hours and last played
- [ ] Glass tiles for the games; the focused one is larger with an ember ring and a glow
- [ ] A glass pill of button hints along the bottom

## 8 solid: glass off
- [ ] The same shapes, sizes and places with solid surfaces and no blur
- [ ] Used for Reduce see-through, on battery when chosen, and by itself on a PC too slow to blur
- [ ] When Mantel switches to Solid by itself it tells the person, once, with a way back

## 9 ghome: Home, in glass
- [ ] The Home board (board 11) drawn in glass: the side list, the ember glass card, the glass cards

## 10 rdesk: Mantel refreshed, the desktop
- [ ] No glass: Mantel's dark surfaces, a little lighter and calmer
- [ ] The bar floats above the bottom edge with rounded corners: Hearth button, a search box, the apps (an ember line under the open ones), the tray, the clock and date
- [ ] Windows with larger rounded corners and a thin light edge; minimize, maximize, close on the right
- [ ] Hearth Files refreshed: the selected row tinted ember, folders as soft tiles
- [ ] Ember pill buttons

## 11 rhome: Mantel refreshed, Home
- [ ] A Home board: a side list (Home, Games, Your PCs, Store, Helper, Remote Play; System: Settings, Notifications with a count) with the person at the bottom
- [ ] "Good morning / afternoon / evening, <name>", the day and date, "N things need you"
- [ ] "What the helper changed" and "＋ Ask the Helper" at the top right
- [ ] The big ember card: the game to continue, one line about it, "Play", a second action, and a ring with hours played
- [ ] Your PCs: each PC with a dot (on / asleep), and "This PC", "On · N ms", "Asleep", "On · away"
- [ ] Four small cards: Games (how many, across how many PCs), Updates (how many, which), Free space (of how much), App start
- [ ] Every number is read live, never a saved guess (red flag 18)

## 12 rmenu: Mantel refreshed, the menu and quick settings
- [ ] The menu: search, Pinned (two rows of six, "All apps ›"), Jump back in, the person with lock and power
- [ ] Quick settings: six tiles in two columns (ember when on) with a state line, volume and brightness sliders, battery, "All settings"
- [ ] The bar's Hearth button ringed in ember while the menu is open

## Everywhere
- [ ] The look is remembered and never changes by itself, except the Solid fallback, which says so and can be undone (red flag 9)
- [ ] Controller, mouse, keyboard and touch all work on every board; focus is always visible (red flag 21)
- [ ] Fits every screen at 100, 125, 150 and 200 % (red flag 16)
- [ ] Reduce motion is followed; nothing draws while nothing moves (red flag 19)
- [ ] Measured on the ROG Ally and the laptop: no dropped frames with Glass on, or Solid is used there
- [ ] CI pictures of each board beside its mockup, at 100 % and 150 %
