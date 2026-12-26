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
- [x] The search box with what you type — hosts/android-tv/app/src/main/assets/tv/search.js: "aria-label=\"Search box\""
- [x] Best match (the picture has it as a plain card, with nothing lit) — hosts/android-tv/app/src/main/assets/tv/search.js: "<b>Best match</b>"
- [x] Everywhere else: My Media, music and playlists, games on your PC, Settings; also Theater, apps, inputs and your PCs (picture albums aren't: My Media has no pictures page) — hosts/android-tv/app/src/main/assets/tv/search.js: "<b>Everywhere else</b>"
- [x] Quick settings beside it, with All settings — hosts/android-tv/app/src/main/assets/tv/quick.js: "All settings</button>"
- [x] Eight tiles: Wi-Fi, Bluetooth, Hearth Link, Night light, Quiet, Couch room, Sleep timer, Dark (Night light warms Hearth TV's own pages and videos, not other apps; Couch room is the room on your PC) — hosts/android-tv/app/src/main/assets/tv/quick.js: "['sleep', 'clock', 'Sleep timer'"
- [x] Volume (when the TV leaves it to a soundbar, the bar says so) — hosts/android-tv/app/src/main/assets/tv/quick.js: "slide('vol', 'volume', 'Volume'"
- [x] Brightness (Android gives apps no brightness on a TV set, so on a TV the bar says it's in the TV's picture settings and opens them; it slides on other devices) — hosts/android-tv/app/src/main/assets/tv/quick.js: "Brightness is in the TV"
- [x] What's playing: art, title, last, pause, next (My Media's music, and other apps' once you press Allow; their art isn't shown) — hosts/android-tv/app/src/main/assets/tv/quick.js: "class=\"qart\""

## Settings (TVArcade3, TVGlass3)
- [x] Find a setting — hosts/android-tv/app/src/main/assets/tv/settings.js: "aria-label=\"Find a setting\""
- [x] The PC's sections down the side: System, Bluetooth & devices, Network & internet, Personalization, Apps, Accounts, Accessibility, Updates — hosts/android-tv/app/src/main/assets/tv/rules.js: "{ id: 'Bluetooth & devices', icon: 'bt'"
- [x] Hearth's own under Hearth: TV, inputs & remote, My Media, Theater, Your devices, Help & logs — hosts/android-tv/app/src/main/assets/tv/rules.js: "{ id: 'TV, inputs & remote', icon: 'couch'"
- [x] Personalization: Follow my PC — hosts/android-tv/app/src/main/java/dev/hearthos/tv/PcFollow.kt: "object PcFollow"
- [x] Look: Arcade, Glass, Solid as pictures — hosts/android-tv/app/src/main/assets/tv/settings.js: "function looksHtml()"
- [x] Accent: the six colors — hosts/android-tv/app/src/main/assets/tv/rules.js: "R.ACCENTS = "
- [x] Home page: what's on it and in which order (the order is your apps'; the banner, tiles and rows keep their places) — hosts/android-tv/app/src/main/assets/tv/settings.js: "'Which apps, and their order'"
- [x] Text size — hosts/android-tv/app/src/main/assets/tv/settings.js: "pick('Text size', 'For the couch'"
- [x] Screensaver — hosts/android-tv/app/src/main/assets/tv/settings.js: "button('Screensaver'"

## Beside the pictures (asked for with them)
- [x] Notifications under quick settings: an update, a 3D print with Watch, what your devices sent, other apps' once allowed, Clear all — hosts/android-tv/app/src/main/assets/tv/quick.js: "Clear all"
- [x] The remote's keyboard under the search box while you type, voice, and search in another app — hosts/android-tv/app/src/main/assets/tv/search.js: "in another app"
- [x] Every setting the TV had is in one of the sections, and the Hearth OS looks are still there — tools/tv-quick-check.js: "a setting got lost"
- [x] Wallpaper, and Go back to how it was — hosts/android-tv/app/src/main/assets/tv/settings.js: "Go back to how it was"
