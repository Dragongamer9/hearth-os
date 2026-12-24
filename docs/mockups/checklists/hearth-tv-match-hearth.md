# Hearth TV matched to Hearth (approved Dec 24, 2026)

The owner, Dec 24: "Same with Hearth TV" (after "make Hearth truck more inline with Hearth its self"), then "looks good"
and "Build both, start on Arcade". Sources: hearth-workspace hearth/mockups/2026-12-24-truck-tv-match-hearth.

Mockups: hearth-tv-match-hearth/TVArcade1.jpg, hearth-tv-match-hearth/TVArcade2.jpg, hearth-tv-match-hearth/TVArcade3.jpg, hearth-tv-match-hearth/TVGlass1.jpg, hearth-tv-match-hearth/TVGlass2.jpg, hearth-tv-match-hearth/TVGlass3.jpg
Release: next

Everything here needs testing on a device (the TV).

## Both looks
- [x] Arcade: black, cut corners, the cyan to pink edge, slanted light behind, Chakra Petch — hosts/android-tv/app/src/main/assets/tv/looks.js: "label: 'Arcade'"
- [x] Glass: see-through panels over color, Inter, the warm accent (the color behind is blurred in a picture beforehand, so a TV doesn't have to) — hosts/android-tv/app/src/main/assets/tv/tv.css: "url(look/glass-panel.jpg)"
- [x] Solid, the third choice — hosts/android-tv/app/src/main/assets/tv/looks.js: "label: 'Solid'"
- [x] Every other screen wears the look too (Apps, My Media, a show, the player, Theater, setup, profiles, inputs, boxes) — tools/tv-ui-check.js: "const LOOKSHOTS = ["
- [x] The focus, clear in each look: Arcade's pink ring and glow, Glass's white ring (Arcade's has a dark gap, so it shows on the pink Resume button too) — hosts/android-tv/app/src/main/assets/tv/tv.css: "--ringOn:"
- [x] Hearth's own icons, the same drawings — hosts/android-tv/app/src/main/assets/tv/icons.js: "Hearth's own icons"
- [x] Arcade is what comes up, once, with one press back to how it was — hosts/android-tv/app/src/main/assets/tv/looks.js: "function moveToHearth(raw)"

## Hearth's bar
- [x] The pink corner with the flame and Hearth, and the lit line stepping up round the place you're on (Arcade) — hosts/android-tv/app/src/main/assets/tv/tv.js: "The lit line steps up round the place you're on."
- [x] The floating pill with the round flame and the lit place (Glass) — hosts/android-tv/app/src/main/assets/tv/tv.css: ".hflame { width: 70px; height: 70px; border-radius: 50%;"
- [x] Home, Apps, My Media, Theater, Games, Inputs, Search — hosts/android-tv/app/src/main/assets/tv/tv.js: "p.push(['games', 'games', 'Games']);"
- [x] Wi-Fi, settings, the clock, who's watching — hosts/android-tv/app/src/main/assets/tv/tv.js: "data-key=\"bar-wifi\" data-act=\"quick\""

## Home (TVArcade1, TVGlass1)
- [x] The banner: Keep watching, from your PC; the title; season, episode and minutes left; how far — hosts/android-tv/app/src/main/assets/tv/home.js: "Keep watching, from your PC"
- [x] Resume and All episodes (Pin and the next banner are small, in the banner's other corner, so nothing Home could do is lost) — hosts/android-tv/app/src/main/assets/tv/home.js: "data-act=\"heroPlay\" data-menu=\"hero\""
- [x] Good evening and the name; the day and the weather (the place your PC's weather or Night light has; with no place picked there, the date) — hosts/android-tv/app/src/main/assets/tv/home.js: "H.greeting = function"
- [x] Your PC: On, ready to play on this TV — hosts/android-tv/app/src/main/assets/tv/home.js: "On, ready to play on this TV"
- [x] ROG Ally: asleep (Hearth Link can't tell asleep from off, so it says "Off or asleep" and when it was last on) — hosts/android-tv/app/src/main/assets/tv/home.js: "'Off or asleep' + seen(p)"
- [x] The 3D print: its name, percent, time left and how far, from your PC's printers — hosts/android-tv/app/src/main/assets/tv/home.js: "H.printerRow = function"
- [x] Your truck (whether it's on and when it was last on; the truck doesn't share its locks or fuel over Hearth Link, so "Locked, 62 % fuel" isn't made up) — hosts/android-tv/app/src/main/assets/tv/home.js: "'Parked or off' + seen(truck)"
- [x] Eight tiles: My Media, Theater, Play a PC, Music, Browser, Hearth Store, HDMI 1, All apps (the HDMI one is the input with a signal, by the name you gave it) — hosts/android-tv/app/src/main/assets/tv/home.js: "'Hearth Store', '#f0793a', 'go', 'store'"
- [x] Five cards across: what you're watching with minutes left and how far, what's new, what's saved — hosts/android-tv/app/src/main/assets/tv/home.js: "H.watching = function"
- [x] Games and Play a PC open your PCs, played on the TV with Hearth Stream — hosts/android-tv/app/src/main/assets/tv/places.js: "T.playPc = function (p)"

## Search and quick settings (TVArcade2, TVGlass2)
- [ ] The search box with what you type
- [ ] Best match, lit, with OK
- [ ] Everywhere else: My Media, Music, games on your PC, Settings
- [ ] Quick settings beside it, with All settings
- [ ] Eight tiles: Wi-Fi, Bluetooth, Hearth Link, Night light, Quiet, Couch room, Sleep timer, Dark
- [ ] Volume
- [ ] Brightness
- [ ] What's playing: art, title, last, pause, next

## Settings (TVArcade3, TVGlass3)
- [ ] Find a setting
- [ ] The PC's sections down the side: System, Bluetooth & devices, Network & internet, Personalization, Apps, Accounts, Accessibility, Updates
- [ ] Hearth's own under Hearth: TV, inputs & remote, My Media, Theater, Your devices, Help & logs
- [ ] Personalization: Follow my PC
- [ ] Look: Arcade, Glass, Solid as pictures
- [ ] Accent: the six colors
- [ ] Home page: what's on it and in which order
- [ ] Text size
- [ ] Screensaver
