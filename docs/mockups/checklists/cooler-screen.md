# Hearth Cooler Screen (approved Dec 6, 2026)

The owner, Dec 2: wants Hearth's own app for his Corsair Nautilus II 360 RS LCD's screen; Dec 6: "Hearth Cooler screen
make some mockups", "looks good", "Finish it". A Hearth Store app (not built in, red flag 15): hosts/hearth-ui/apps/
cooler-screen (the app, and `--show`, the user service that draws on the cooler's screen), with its own section in
both Settings apps (cats/cooler.rs, SetCoolerScreen.qml). Ships as a Store app (hearth-cooler-screen-app) plus Store
updates of Settings and Mantel. Sources: hearth-workspace hearth/mockups/2026-12-06-cooler-screen.

Mockups: cooler-screen/cooler-1-gallery.png, cooler-screen/cooler-2-faces.png, cooler-screen/cooler-3-temps.png, cooler-screen/cooler-4-playing.png, cooler-screen/cooler-5-warnings.png, cooler-screen/cooler-6-screen.png
Release: next

## Board 1: what it can show (the faces, 640 x 480)
- [x] Temperatures: two big three-quarter rings (CPU in the accent, GPU in gold) with the temperature and its name — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "ring(pm, cx, 210.0, 118.0"
- [x] Temperatures: Coolant, Fans and Pump along the bottom (°F, RPM with commas) — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "along the bottom: "
- [x] Clock: the time, the date in the accent, CPU · GPU · the weather outside — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "{} outside"
- [x] While you play: the game's name · playing, frames a second big, GPU / GPU load / CPU / VRAM bars, Played … · on the TV — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "frames a second"
- [x] Your picture or GIF, filling the screen, with its name · plays on its own — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "plays on its own"
- [x] Now playing: the art, Now playing, the song, the artist in the accent, its bar and times — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "Now playing"
- [x] Ithil: her orb with eyes, what she says, Ithil · listening (since the owner's Dec 11 "her Room": the fallback when her room can't be drawn; her room: checklists/cooler-screen-ithil.md) — hosts/hearth-ui/apps/cooler-screen/src/face.rs: "Ithil · listening"
- [x] They take turns, or one stays on (the service draws them on the cooler's screen) — hosts/hearth-ui/apps/cooler-screen/src/show.rs: "create_layer_surface"

## Board 2: Faces
- [x] The side: the app's mark, Cooler Screen and the cooler's name; Faces, While you play, Warnings, Screen, About — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "tb(\"Cooler Screen\", 15.0, p.text)"
- [x] The cooler's screen as it shows now, framed, with On the cooler now · next: Clock in 8 s under it — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "On the cooler now · next: {} in {s} s"
- [x] Taking turns: each face with its handle, small picture, name and what it shows, a switch and › — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "row.mini = Some(id.clone());"
- [x] While you play: On its own page › — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "On its own page"
- [x] Each one stays: 10 seconds ▾ — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Each one stays"
- [x] Drag to change the order (or hold A on a controller: hold picks a face up, Up and Down move it, letting go puts it down) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "or hold A on a controller"
- [x] Holding A is read as a hold (A counts on letting go) — hosts/hearth-ui/apps/cooler-screen/src/pad.rs: "Button::AHold"
- [x] Along the bottom on every page: A Select, B Back, X Show on the cooler now, LB RB Previous / next page — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "on every page, as on the boards"
- [x] The app's round ❄ mark on its colours, beside Cooler Screen and in the title bar; the side's icons (🖼 Faces, 🎮 While you play, 🌡 Warnings, ☀ Screen, ℹ About) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "k::mark(\"❄\", k::rgb(\"#ff9a52\"), k::rgb(\"#d9531e\"), 44.0)"

## Board 3: Faces › Temperatures
- [x] Faces › Temperatures, with How it looks with these choices under the picture — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "How it looks with these choices"
- [x] The two big rings: Left ring and Right ring ▾ (CPU, GPU, coolant temperature, CPU or GPU load) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "The two big rings"
- [x] Along the bottom: Coolant temperature, Fan speed, Pump speed, CPU load, Drive temperature, ticked — hosts/hearth-ui/apps/cooler-screen/src/conf.rs: "Your fastest drive"
- [x] Temperatures in °F ▾ — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Temperatures in"
- [x] The rows' icons: ◔ Left ring, ◕ Right ring, 🌡 Temperatures in — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "sel_row(G::RingLeft, \"Left ring\""

## Board 4: While you play
- [x] The game face, with Iron Horizon is running: this face takes over — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "is running: this face takes over"
- [x] Show game stats while a game runs (Steam, Game Mode, Beacon and Hearth games…) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Show game stats while a game runs"
- [x] What it shows: frames a second, GPU temperature, GPU load, CPU load, graphics memory, how long you've played — hosts/hearth-ui/apps/cooler-screen/src/conf.rs: "How long you've played"
- [x] Game Mode's games on the cooler's screen too: Hearth's gamescope leases it to hearth-cooler-kms in Steam's Game Mode, "Show the cooler screen in Game Mode" (needs testing on a device) — hosts/linux/session/nimbus-session: "HEARTH_GAMESCOPE_LEASE=\"$cgs_out\""
- [x] Frames a second come from the game's own counter (MangoHud) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Frames a second come from the game's own counter (MangoHud)"

## Board 5: Warnings
- [x] The picture when the CPU is too hot: the orange line CPU is hot · 194°F, the rings in orange — hosts/hearth-ui/apps/cooler-screen/src/warn.rs: "is hot · {:.0}°{}"
- [x] Show temperatures when something gets hot — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Show temperatures when something gets hot"
- [x] CPU hot at 185°F, GPU hot at 176°F, Coolant hot at 104°F, each a slider — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Coolant hot at"
- [x] Also tell me on the desktop (what's hot and which app is using the most) — hosts/hearth-ui/apps/cooler-screen/src/warn.rs: "is using the most right now"
- [x] The pump stopped: Always — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "The pump stopped"
- [x] The rows' icons: 🔥 Show temperatures, 🖥 CPU, 🎮 GPU, 💧 Coolant, 🔔 desktop, ⚙ pump — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "limit(a, G::Drop, \"Coolant hot at\""

## Board 6: Screen
- [x] The cooler's screen isn't connected, why, and Look again — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Right::Button(\"Look again\".into())"
- [x] Brightness, a slider, 70% — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Right::Slider(\"brightness\""
- [x] Turn the picture ▾ (to match how the pump is mounted) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "To match how the pump is mounted"
- [x] Dim at night, 10 PM to 7 AM, down to 20%, a switch and › — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "\"Dim at night\""
- [x] Turn off when the PC sleeps or locks — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Turn off when the PC sleeps or locks"
- [x] Only the board's rows on Screen (its on/off switch is on About, and on Faces while it's off) — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "board 6's Screen page has no switch of its own"
- [x] Never use it as a desktop screen: Always — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "Never use it as a desktop screen"
- [x] In Settings: Settings › Hearth › Cooler screen, findable by searching "cooler" (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] The ⚠ beside "The cooler's screen isn't connected"; the rows' icons: ☀ Brightness, ↻ Turn the picture, 🌙 Dim at night, 💤 Turn off when the PC sleeps, 🖥 Never a desktop screen, ⚙ In Settings — hosts/hearth-ui/apps/cooler-screen/src/view.rs: "r(Some(G::Warn), e, \"Its DisplayPort"
