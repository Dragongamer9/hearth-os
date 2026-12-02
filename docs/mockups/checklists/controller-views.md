# Controller views for every Hearth app (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-controller-views)

Mockups: controller-views/01-forge.png, controller-views/02-capture.png, controller-views/03-passwords.png, controller-views/04-listen.png, controller-views/05-imagine.png, controller-views/06-lights.png, controller-views/07-bottles.png, controller-views/08-proton-manager.png, controller-views/09-game-fixer.png, controller-views/10-cloud.png, controller-views/11-shield.png, controller-views/12-home.png, controller-views/13-ideas.png, controller-views/14-beat-maker.png, controller-views/15-hearth-3d.png, controller-views/16-g15.png, controller-views/17-mouse.png, controller-views/18-remap.png, controller-views/19-resmon.png, controller-views/20-reliability.png, controller-views/21-system-restore.png, controller-views/22-retro-to-steam.png, controller-views/23-overlay.png, controller-views/24-files.png, controller-views/25-task-manager.png, controller-views/26-studio.png, controller-views/27-family.png, controller-views/28-saves.png, controller-views/29-games.png, controller-views/30-controller-lab.png, controller-views/31-remote-play.png, controller-views/32-command-center.png, controller-views/33-ithil.png, controller-views/34-beacon.png, controller-views/35-usb-maker.png, controller-views/36-harvest.png, controller-views/37-cad.png, controller-views/38-buddy.png
Release: next

The owner, Dec 1: "make mockups of all the apps that don't have a controller mode", then "For all the other apps that
don't have controller mode make me more mockups", then "Ok looks good". One controller view per app, in the style of
the approved Memory, Cleanup and Mod Manager views. Each ships in that app's own Hearth Store update (red flag 14);
the view switches on by itself when a controller is used and back with the mouse, touch or keys; only the app in
front reacts (hearth_ui::focus); the page scrolls with the selection (hearth_ui::follow).

## Every board

- [x] The app's mark, name and subtitle; LB, the pages, RB (the page's own picked) — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "push(hint(p, fit, \"LB\", \"\", false))"
- [x] Big tiles; the selected row, card or button lit in the accent with a ring — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "let line = if sel { Some((p.accent, 2.5)) } else { None };"
- [x] Button hints along the bottom (the app's own, then B Back, LB RB Pages) and ⧉ Close at the right — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "hint(p, fit, \"\u29c9\", \"Close\", false)"
- [x] Switches to the controller view by itself when a controller is used, back with the mouse, touch or keys — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "pub fn pressed(&mut self) -> bool {"
- [x] Colours from the person's theme — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "Pal::mix(p.panel, p.accent, 0.16)"
- [x] The credit at the bottom right of each board — hosts/hearth-ui/apps/oss-kit-a/src/tv.rs: "the controller view, on a handheld or a TV: switches by itself when a controller is used"

## Board 1 (01-forge): Hearth Forge

- [x] FO mark, Hearth Forge, "3D models from a photo or a few words · on chris-hearth's RTX 5070"; pages Make / Your models / Engines / Settings — hosts/hearth-ui/apps/forge/src/tv.rs: "\"Hearth Forge\""
- [x] MAKE A MODEL: A knight's helmet From your photo · Hunyuan3D 2.1 · about 40 s on the 5070; buttons A Make it, X Take a photo, Y Type words — hosts/hearth-ui/apps/forge/src/tv.rs: "Make a model"
- [x] WHILE IT'S MADE: Shape, Textures, Ready for Hearth Engine — hosts/hearth-ui/apps/forge/src/tv.rs: "while it's made"
- [x] YOUR MODELS: Knight helmet, Mossy rock, Crystal, Old lantern — hosts/hearth-ui/apps/forge/src/tv.rs: "Your models"
- [x] Hints: A Make it, X Photo, Y Words, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/forge/src/tv.rs: "(\"A\", \"Make it\")"

## Board 2 (02-capture): Capture

- [x] CA mark, Capture, "Screenshots and clips"; pages Take / Recent / Record / Settings — hosts/hearth-ui/apps/capture/src/tv.rs: "\"Capture\""
- [x] TAKE A SCREENSHOT: An area, The window in front, This screen, Every screen, A scrolling capture — hosts/hearth-ui/apps/capture/src/tv.rs: "Take a screenshot"
- [x] AFTER IT'S TAKEN: Open the editor, Copy it, Wait before taking — hosts/hearth-ui/apps/capture/src/tv.rs: "After it's taken"
- [x] RECENT: Desktop · 4:02 PM, Skyrim · 3:51 PM, Files · 3:20 PM, Clip · 0:30 — hosts/hearth-ui/apps/capture/src/tv.rs: "Recent"
- [x] Hints: A Take it, Y Record, X Open, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/capture/src/tv.rs: "(\"A\", \"Take it\")"

## Board 3 (03-passwords): Hearth Passwords

- [x] PW mark, Hearth Passwords, "Your vault on your own server · unlocked"; pages All / Logins / Cards / Notes / Settings — hosts/hearth-ui/apps/passwords/src/tv.rs: "\"Hearth Passwords\""
- [x] SEARCH · TYPE OR Y FOR THE KEYBOARD: GitHub, Steam, Discord, Nexus Mods, Tailscale, Proton Mail — hosts/hearth-ui/apps/passwords/src/tv.rs: "Search"
- [x] GITHUB: Username, Password, Two-step code; buttons A Copy password, X Show — hosts/hearth-ui/apps/passwords/src/tv.rs: "(\"A\", \"Copy password\")"
- [x] Hints: A Copy, X Show, Y Search, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/passwords/src/tv.rs: "(\"A\", \"Copy\")"

## Board 4 (04-listen): Hearth Listen

- [x] LI mark, Hearth Listen, "Speech to words on this PC"; pages Recordings / Live captions / Settings — hosts/hearth-ui/apps/listen/src/tv.rs: "\"Hearth Listen\""
- [x] RECORDINGS: Voice memo · truck console, Noclip lines read-through, Call with Dad, Ideas for Iron Horizon — hosts/hearth-ui/apps/listen/src/tv.rs: "Recordings"
- [x] Buttons: buttons Y Record now, X Live captions — hosts/hearth-ui/apps/listen/src/tv.rs: "buttons"
- [x] WHAT WAS SAID: text: 0:00 You · The console goes in the middle seat spot, the inverter under it… 0:41 You · Xbo…; buttons A Play from here, X Send to Voice Studio — hosts/hearth-ui/apps/listen/src/tv.rs: "What was said"
- [x] Hints: A Play, Y Record, X Captions, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/listen/src/tv.rs: "(\"A\", \"Play\")"

## Board 5 (05-imagine): Hearth Imagine

- [x] IM mark, Hearth Imagine, "Pictures from words · ComfyUI on chris-hearth"; pages Make / Pictures / Queue / Models — hosts/hearth-ui/apps/imagine/src/tv.rs: "\"Hearth Imagine\""
- [x] SAY WHAT YOU WANT: Model, Size, How many; buttons A Make 4, Y Type — hosts/hearth-ui/apps/imagine/src/tv.rs: "Say what you want"
- [x] JUST MADE: 4 pictures — hosts/hearth-ui/apps/imagine/src/tv.rs: "just made"
- [x] Hints: A Make, Y Type, X Save, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/imagine/src/tv.rs: "(\"A\", \"Make\")"

## Board 6 (06-lights): Hearth Lights

- [x] LT mark, Hearth Lights, "Every RGB light in the PC · OpenRGB"; pages All / Keyboard / Mouse / Case / Profiles — hosts/hearth-ui/apps/lights/src/tv.rs: "\"Hearth Lights\""
- [x] EVERYTHING: Effect, Speed, Brightness — hosts/hearth-ui/apps/lights/src/tv.rs: "Everything"
- [x] PARTS: Keyboard, Mouse, RAM, Case fans — hosts/hearth-ui/apps/lights/src/tv.rs: "Parts"
- [x] Hints: A Pick, ◀ ▶ Change, X Off, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/lights/src/tv.rs: "(\"A\", \"Pick\")"

## Board 7 (07-bottles): Hearth Bottles

- [x] BO mark, Hearth Bottles, "Windows apps, each in its own bottle"; pages Bottles / Running / Get a program / Settings — hosts/hearth-ui/apps/bottles/src/tv.rs: "\"Hearth Bottles\""
- [x] YOUR BOTTLES: Gaming, Office, Old games — hosts/hearth-ui/apps/bottles/src/tv.rs: "Your bottles"
- [x] IN GAMING: Battle.net, EA app, Ubisoft Connect, GOG Galaxy; buttons A Start it, Y Snapshot, X Settings — hosts/hearth-ui/apps/bottles/src/tv.rs: "format!(\"In {}\", bt.name)"
- [x] Hints: A Start, Y Snapshot, X Settings, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/bottles/src/tv.rs: "(\"A\", \"Start\")"

## Board 8 (08-proton-manager): Proton Manager

- [x] PM mark, Proton Manager, "What runs your Windows games"; pages On this device / Get more / Per game — hosts/hearth-ui/apps/proton-manager/src/tv.rs: "\"Proton Manager\""
- [x] ON THIS DEVICE: Proton Hearth 9-4, Proton-GE 9-20, Proton 9.0 (Valve), Proton Experimental — hosts/hearth-ui/apps/proton-manager/src/tv.rs: "On this device"
- [x] PROTON HEARTH 9-4: text: Valve's Proton with Hearth's fixes. Used by 41 games, including Skyrim, Elden Ring and Cyb…; buttons A Make default, X Remove — hosts/hearth-ui/apps/proton-manager/src/tv.rs: "\"Make default\""
- [x] GET MORE: Proton-GE 9-21, Luxtorpeda — hosts/hearth-ui/apps/proton-manager/src/tv.rs: "Get more"
- [x] Hints: A Pick, X Remove, Y Get, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/proton-manager/src/tv.rs: "(\"A\", \"Pick\")"

## Board 9 (09-game-fixer): Hearth Game Fixer

- [x] GF mark, Hearth Game Fixer, "Any Windows game, with the community's fixes · Lutris"; pages Games / Fixes / Logs / Settings — hosts/hearth-ui/apps/game-fixer/src/tv.rs: "\"Hearth Game Fixer\""
- [x] GAMES: Universe at War, Battle for Middle-earth II, Trains 2010 — hosts/hearth-ui/apps/game-fixer/src/tv.rs: "Games"
- [x] UNIVERSE AT WAR · FIXES: DirectX 9 from Microsoft, Windows XP mode, Disable the intro videos, Mouse kept in the window; buttons A Play, X Logs — hosts/hearth-ui/apps/game-fixer/src/tv.rs: "Fixes"
- [x] Hints: A Play / on-off, X Logs, Y Settings, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/game-fixer/src/tv.rs: "(\"A\", \"Play / on-off\")"

## Board 10 (10-cloud): Hearth Cloud

- [x] CL mark, Hearth Cloud, "Your own cloud on chris-hearth · Nextcloud"; pages Recent / Files / Calendar / Contacts / Shared — hosts/hearth-ui/apps/cloud/src/tv.rs: "\"Hearth Cloud\""
- [x] RECENT FILES: Truck console plan.pdf, Iron Horizon map.png, Taxes 2026.xlsx, Noclip lines.txt — hosts/hearth-ui/apps/cloud/src/tv.rs: "Recent files"
- [x] TODAY: Work, Dad's printer filament — hosts/hearth-ui/apps/cloud/src/tv.rs: "today"
- [x] SPACE: 380 GB of 1 TB used — hosts/hearth-ui/apps/cloud/src/tv.rs: "space"
- [x] Hints: A Open, X Share, Y Search, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/cloud/src/tv.rs: "(\"A\", \"Open\")"

## Board 11 (11-shield): Hearth Shield

- [x] SH mark, Hearth Shield, "Ads and trackers blocked for every device at home"; pages Today / Devices / Asked / Lists — hosts/hearth-ui/apps/shield/src/tv.rs: "\"Hearth Shield\""
- [x] TODAY: 18,402 asked 4,117 blocked · 22%; buttons A Pause 10 min, X Turn off — hosts/hearth-ui/apps/shield/src/tv.rs: "\"Pause 10 min\""
- [x] DEVICES: chris-hearth, ROG Xbox Ally, TCL TV, Phone — hosts/hearth-ui/apps/shield/src/tv.rs: "Devices"
- [x] Hints: A Pick, X Off, Y Rules, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/shield/src/tv.rs: "if side { \"Pause\" } else { \"Pick\" }"

## Board 12 (12-home): Hearth Home

- [x] HO mark, Hearth Home, "Your smart home · Home Assistant"; pages Rooms / Climate / Cameras / Energy / Scenes — hosts/hearth-ui/apps/home/src/tv.rs: "\"Hearth Home\""
- [x] LIVING ROOM: Ceiling light, Lamp, TV light strip, Fan — hosts/hearth-ui/apps/home/src/tv.rs: "tv::tile(&p, fit, true, c.spacing(8.0))"
- [x] SCENES: Movie night, Good night — hosts/hearth-ui/apps/home/src/tv.rs: "Scenes"
- [x] THERMOSTAT: 71° heating to 72° · inside 69°; buttons ◀ Cooler, ▶ Warmer — hosts/hearth-ui/apps/home/src/tv.rs: "thermostat"
- [x] Hints: A On / off, ◀ ▶ Dim, X Room, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/home/src/tv.rs: "(\"A\", \"On / off\")"

## Board 13 (13-ideas): Hearth Ideas

- [x] ID mark, Hearth Ideas, "Ideas people sent from Describe it"; pages Inbox / On the roadmap / Being built / Shipped — hosts/hearth-ui/apps/ideas/src/tv.rs: "\"Hearth Ideas\""
- [x] INBOX · 12: A dark mode for the Store, Battery widget for the Ally, Mod Manager on the TV, Bigger clock in Game Mode — hosts/hearth-ui/apps/ideas/src/tv.rs: "Inbox"
- [x] A DARK MODE FOR THE STORE: text: "The Store is too bright at night on my Ally." · and 6 more saying the same, Nov 24 – Dec …; buttons A Build it with my AI team, X Roadmap, Y Later — hosts/hearth-ui/apps/ideas/src/tv.rs: "Build it with my AI team"
- [x] Hints: A Build it, X Roadmap, Y Later, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/ideas/src/tv.rs: "(\"A\", \"Build it\")"

## Board 14 (14-beat-maker): Hearth Beat Maker

- [x] BM mark, Hearth Beat Maker, "Night drive · 120 BPM · built on LMMS"; pages Beat / Song / Piano roll / Instruments — hosts/hearth-ui/apps/beat-maker/src/tv.rs: "\"Hearth Beat Maker\""
- [x] BEAT · PATTERN 1: Kick Snare Hi-hat Clap Bass — hosts/hearth-ui/apps/beat-maker/src/tv.rs: "pattern"
- [x] PLAYING: Tempo, Pattern, Swing; buttons ≡ Play, Y Save — hosts/hearth-ui/apps/beat-maker/src/tv.rs: "playing"
- [x] Hints: A Step on / off, ≡ Play, X Sound, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/beat-maker/src/tv.rs: "(\"X\", \"Sound\")"

## Board 15 (15-hearth-3d): Hearth 3D

- [x] 3D mark, Hearth 3D, "Old lantern.blend · Blender underneath"; pages Model / Scene / Materials / Render — hosts/hearth-ui/apps/hearth-3d/src/tv.rs: "\"Hearth 3D\""
- [x] VIEW · ORBIT WITH THE RIGHT STICK: the picture — hosts/hearth-ui/apps/hearth-3d/src/tv.rs: "Orbit with the right stick"
- [x] SCENE: Lantern, Glass, Light, Camera — hosts/hearth-ui/apps/hearth-3d/src/tv.rs: "Scene"
- [x] LANTERN: Move, Turn, Size; buttons A Pick, Y Render — hosts/hearth-ui/apps/hearth-3d/src/tv.rs: "[\"LS\", \"LT + LS\", \"RT + LS\"]"
- [x] Hints: A Pick, RS Orbit, Y Render, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/hearth-3d/src/tv.rs: "(\"A\", \"Pick\")"

## Board 16 (16-g15): G15 Keyboard

- [x] G mark, G15 Keyboard, "Logitech G15 · its screen, G-keys and lights"; pages G-keys / Screen / Lights / Macros — hosts/hearth-ui/apps/g15/src/app/tv.rs: "\"G15 Keyboard\""
- [x] G-KEYS · SET M1: G1, G2, G3, G4, G5, G6 — hosts/hearth-ui/apps/g15/src/app/tv.rs: "G-keys"
- [x] THE SCREEN: Shows — hosts/hearth-ui/apps/g15/src/app/tv.rs: "The screen"
- [x] Hints: A Change, X Record a macro, Y Set M2, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/g15/src/app/tv.rs: "1 => \"Set M2\""

## Board 17 (17-mouse): Hearth Mouse

- [x] MO mark, Hearth Mouse, "Logitech G502 X · libratbag"; pages DPI / Buttons / Lights / Profiles — hosts/hearth-ui/apps/mouse/src/tv.rs: "\"Hearth Mouse\""
- [x] DPI STEPS: Step 1, Step 2, Step 3, Step 4 — hosts/hearth-ui/apps/mouse/src/tv.rs: "DPI steps"
- [x] MORE: Report rate, Angle snapping — hosts/hearth-ui/apps/mouse/src/tv.rs: "report rate"
- [x] STEP 2: 1,600 DPI · ◀ ▶ by 50, LB RB by 400 — hosts/hearth-ui/apps/mouse/src/tv.rs: "DPI"
- [x] Hints: A Pick, ◀ ▶ Change, Y Profile, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/mouse/src/tv.rs: "(\"A\", \"Pick\")"

## Board 18 (18-remap): Hearth Remap

- [x] RM mark, Hearth Remap, "Any key, mouse or controller button, your way"; pages Devices / Profiles / Running — hosts/hearth-ui/apps/remap/src/tv.rs: "\"Hearth Remap\""
- [x] DEVICES: Legion Go S controller, Keyboard, Mouse — hosts/hearth-ui/apps/remap/src/tv.rs: "Devices"
- [x] LEGION GO S · FOR SKYRIM: Back paddle left, Back paddle right, Y held; buttons A Change it, X Press to find — hosts/hearth-ui/apps/remap/src/tv.rs: "format!(\"{} · for {}\", a.dev, a.preset)"
- [x] Hints: A Change, X Find a key, Y Profile, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/remap/src/tv.rs: "(\"A\", \"Change\")"

## Board 19 (19-resmon): Resource Monitor

- [x] RE mark, Resource Monitor, "What this device is doing"; pages Your PC / Processor / Memory / Disk / Network / Graphics — hosts/hearth-ui/apps/resmon/src/tv.rs: "\"Resource Monitor\""
- [x] RIGHT NOW: Processor 23% Memory 61% Graphics 74% Disk 8% — hosts/hearth-ui/apps/resmon/src/tv.rs: "Right now"
- [x] USING THE MOST: Skyrim SE, Steam, Hearth Store, Discord; buttons X End task — hosts/hearth-ui/apps/resmon/src/tv.rs: "using the most"
- [x] Hints: A Details, X End task, Y Sort, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/resmon/src/tv.rs: "(\"A\", \"Details\")"

## Board 20 (20-reliability): Reliability history

- [x] RH mark, Reliability history, "How steady this device has been"; pages Days / Weeks — hosts/hearth-ui/apps/reliability/src/tv.rs: "\"Reliability history\""
- [x] THE LAST 14 DAYS: ◀ ▶ to pick a day — hosts/hearth-ui/apps/reliability/src/tv.rs: "The last 14 days"
- [x] NOV 30: Hearth desktop closed unexpectedly, Mod Manager updated to 1.18.1, Wi-Fi dropped twice; buttons A Details, X Send logs — hosts/hearth-ui/apps/reliability/src/tv.rs: "\"Send logs\""
- [x] Hints: ◀ ▶ Day, A Details, X Send logs, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/reliability/src/tv.rs: "(\"◀ ▶\", \"Day\")"

## Board 21 (21-system-restore): System Restore

- [x] SR mark, System Restore, "Go back to how things were"; pages Restore points / Settings — hosts/hearth-ui/apps/system-restore/src/tv.rs: "\"System Restore\""
- [x] RESTORE POINTS: Running now, Before Mod Manager 1.18.1, Before Mantel 1.18.4, Weekly — hosts/hearth-ui/apps/system-restore/src/tv.rs: "Restore points"
- [x] WHAT WILL CHANGE: Mod Manager, Settings changed since, Your files; buttons A Restore and restart, Y Make one now — hosts/hearth-ui/apps/system-restore/src/tv.rs: "What will change"
- [x] Hints: A Restore, Y Make one, X See changes, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/system-restore/src/tv.rs: "(\"A\", \"Restore\")"

## Board 22 (22-retro-to-steam): Retro to Steam

- [x] RS mark, Retro to Steam, "Your emulator games in Steam, with art"; pages Games / Art / Consoles / Settings — hosts/hearth-ui/apps/retro-to-steam/src/tv.rs: "\"Retro to Steam\""
- [x] 146 GAMES FOUND · 12 NOT IN STEAM YET: Super Mario 64, Sonic 2, Zelda: Minish Cap, Metroid Prime, Spyro, Crash Bandicoot — hosts/hearth-ui/apps/retro-to-steam/src/tv.rs: "games found"
- [x] SONIC 2: Cover, Hero, Logo; buttons A Add to Steam, Y Add all 12 — hosts/hearth-ui/apps/retro-to-steam/src/tv.rs: "\"Add to Steam\""
- [x] Hints: A Add, Y Add all, ◀ ▶ Art, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/retro-to-steam/src/tv.rs: "(\"A\", \"Add\")"

## Board 23 (23-overlay): Hearth Overlay

- [x] OV mark, Hearth Overlay, "The numbers over your games"; pages What shows / Where / Look / Limit / Keys — hosts/hearth-ui/apps/overlay/src/tv.rs: "\"Hearth Overlay\""
- [x] WHAT SHOWS: Frame rate, Frame time graph, Graphics, Processor, Memory, Battery — hosts/hearth-ui/apps/overlay/src/tv.rs: "What shows"
- [x] PREVIEW: 60 FPS · 16.6 ms GPU 74% 71°C CPU 23% 64°C BAT 78% 14 W — hosts/hearth-ui/apps/overlay/src/tv.rs: "preview"
- [x] Hints: A On / off, Y Preview in a game, X For one game, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/overlay/src/tv.rs: "(\"A\", \"On / off\")"

## Board 24 (24-files): Hearth Files

As built: the pages are Here / Places / Recent / Drives, as the later approved rustyfiles board 8 names them (the owner, Dec 2: "Ok"): Here is the folder you're in, Places your home, favourites and network shares, Drives This PC.

- [x] FI mark, Hearth Files, "Home › Pictures"; pages Home / This PC / Recent / Network — hosts/hearth-ui/apps/files/src/tv.rs: "\"Hearth Files\""
- [x] PICTURES · 214 ITEMS: Screenshots, Truck console, Iron Horizon, snow-bridge.png, helmet.png, desktop.png — hosts/hearth-ui/apps/files/src/tv.rs: "items\", a.entries.len()"
- [x] SCREENSHOTS: Open, Copy, Move to…, Rename, Delete; buttons A Open, X Select — hosts/hearth-ui/apps/files/src/tv.rs: "(\"Delete\", \"to the Trash\")"
- [x] Hints: A Open, X Select, Y Menu, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/files/src/tv.rs: "(\"A\", \"Open\")"

## Board 25 (25-task-manager): Task Manager

- [x] TM mark, Task Manager, "What's running"; pages Processes / Performance / Startup apps / Services — hosts/hearth-ui/apps/task-manager/src/tv.rs: "\"Task Manager\""
- [x] APPS · 7: Skyrim Special Edition, Steam, Hearth Store, Discord, Hearth Files (the apps running at the time) — hosts/hearth-ui/apps/task-manager/src/tv.rs: "Apps · {apps} · by"
- [x] SKYRIM SPECIAL EDITION: Processor, Memory, Graphics, Running for; buttons X End task, A Go to it — hosts/hearth-gaming/ui/saves.html: "Bring one back</button>"
- [x] Hints: A Go to it, X End task, Y Sort, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/task-manager/src/tv.rs: "(\"A\", \"Go to it\")"

## Board 26 (26-studio): Hearth Studio

- [x] ST mark, Hearth Studio, "Streaming and recording · OBS underneath"; pages Scenes / Sound / Go live / Settings — hosts/hearth-ui/apps/studio/src/tv.rs: "\"Hearth Studio\""
- [x] WHAT VIEWERS SEE: ● LIVE 1:02:14 — hosts/hearth-ui/apps/studio/src/tv.rs: "What viewers see"
- [x] SCENES: Gameplay, Just chatting, Be right back — hosts/hearth-ui/apps/studio/src/tv.rs: "Scenes"
- [x] SOUND: Game, Microphone, Discord — hosts/hearth-ui/apps/studio/src/tv.rs: "Sound"
- [x] Hints: A Switch scene, Y Save last 30 s, X Stop, B Back, LB RB Pages, ⧉ Close — hosts/hearth-ui/apps/studio/src/tv.rs: "(\"A\", \"Switch scene\")"

## Board 27 (27-family): Family and friends

- [x] ♥ mark, Family and friends, "Who can connect to this PC, and for how long"; pages Friends' PCs / Who can connect / Time limits / Settings — hosts/hearth-ui/apps/family/src/tv.rs: "\"Family and friends\""
- [x] PCS THAT LET YOU CONNECT: Dad's PC, chris-hearth, Living room TV — hosts/hearth-ui/apps/family/src/tv.rs: "PCs that let you connect"
- [x] CONNECTED NOW: Nobody is connected to this PC — hosts/hearth-ui/apps/family/src/tv.rs: "connected now"
- [ ] DAD'S PC: Ask before connecting; buttons A Connect, X Wake it
- [ ] Hints: A Connect, X Wake, Y Limits, B Back, LB RB Pages, ⧉ Close

## Board 28 (28-saves): Saves

- [x] SV mark, Saves, "Every game's saves, backed up and moved between your devices"; pages Games / Backups / Automatic — hosts/hearth-gaming/ui/saves.html: "data-mark=\"SV\""
- [x] GAMES: Skyrim Special Edition, Elden Ring, Cyberpunk 2077, Fallout: New Vegas — hosts/hearth-gaming/ui/saves.html: "function tvDetail(g)"
- [x] SKYRIM SPECIAL EDITION: Back up now, Today, 2:10 PM, Yesterday, 11:48 PM, Nov 29, 6:02 AM; buttons A Back up, X Bring one back — hosts/hearth-gaming/ui/saves.html: "return `Today, ${t}`;"
- [x] Hints: A Back up, X Bring back, Y Automatic, B Back, LB RB Pages, ⧉ Close — hosts/hearth-gaming/ui/saves.html: "['X', 'Bring back'], ['Y', 'Automatic']"

## Board 29 (29-games): Hearth Games

As built: "Add to Steam" is "In Steam Game Mode: ADDED" (Hearth Sync puts every installed game there by itself; there's no separate add).

- [x] HG mark, Hearth Games, "GOG, Epic, Battle.net and Hearth's ports in one library"; pages Library / Stores / Recomps / Downloads / Family — hosts/hearth-gaming/ui/games.js: "const TVTABS = ['library', 'stores', 'recomps', 'downloads', 'family'];"
- [x] LIBRARY · 64 GAMES: Diablo IV, Fortnite, Horizon, The Witcher 3, Ship of Harkinian, Overwatch 2 — hosts/hearth-gaming/ui/games.js: "Library · ${plural(list.length, 'game')}"
- [x] DIABLO IV: Add to Steam, Cloud saves; buttons A Play, X Settings — hosts/hearth-gaming/ui/games.js: "In Steam Game Mode</span>"
- [x] Hints: A Play, X Settings, Y Search, B Back, LB RB Pages, ⧉ Close — hosts/hearth-gaming/ui/games.js: "'<span><b>A</b>Play</span><span><b>X</b>Settings</span><span><b>Y</b>Search</span>'"

## Board 30 (30-controller-lab): Controller Lab

As built: Polling is Connection (USB or Bluetooth and the driver: the app can't read the polling rate), Gyro is Motion sensors yes/none (it's what the controller reports, not a switch).

- [x] CL mark, Controller Lab, "Test, calibrate and fix your controllers"; pages Players / Buttons / Sticks / Rumble / Dead zones — hosts/hearth-gaming/ui/controller-lab.html: "data-mark=\"CL\""
- [x] PLAYER 1 · LEGION GO S CONTROLLER: Left stick · 0.30, 0.60 Right stick · centred A B X Y LB RB LT 40% RT ☰ ⧉ L4 R4 — hosts/hearth-gaming/ui/controller-lab.html: "function tvSticks(p)"
- [x] OTHER PLAYERS: Player 2 · Xbox Wireless Controller, Player 3 · 8BitDo Ultimate — hosts/hearth-gaming/ui/controller-lab.html: "<h3 class=\"cap\">Other players</h3>"
- [x] HOW IT'S DOING: Drift, Battery, Polling, Gyro; buttons A Calibrate, X Measure drift — hosts/hearth-gaming/ui/controller-lab.html: "<h3 class=\"cap\">How it's doing</h3>"
- [x] Hints: A Calibrate, X Drift, Y Rumble, B Back, LB RB Pages, ⧉ Close — hosts/hearth-gaming/ui/controller-lab.html: "[['A', 'Calibrate'], ['X', 'Drift'], ['Y', 'Rumble']]"

## Board 31 (31-remote-play): Console Remote Play

- [ ] RP mark, Console Remote Play, "Play your own Xbox from anywhere"; pages Your Xbox / Stream / Data / Settings
- [ ] YOUR XBOX: Xbox Series X · Living room Asleep · wakes in about 20 s · home network; buttons A Wake and play, X Wake only
- [ ] THE LAST STREAM: Delay, Picture, Network
- [ ] DATA THIS MONTH: Lower quality on phone data
- [ ] Hints: A Play, X Wake, Y Quality, B Back, LB RB Pages, ⧉ Close

## Board 32 (32-command-center): Hearth AI Command Center

- [ ] CC mark, Hearth AI Command Center, "Your AI team: Claude, ChatGPT, FreeBuff and Ithil"; pages Team / Tasks / Approvals / Projects / Settings
- [ ] WAITING FOR YOU · 3: Merge "Store dark mode" into bughunt, Install ffmpeg on chris-hearth, Spend 40 credits on a test run
- [ ] THE TEAM: Claude, ChatGPT, FreeBuff, Ithil
- [ ] MERGE "STORE DARK MODE": text: Claude finished the Store's dark mode on feature/store-dark: 4 files, all checks green, pi…; buttons A Approve, X Deny, Y Look
- [ ] Hints: A Approve, X Deny, Y Look, B Back, LB RB Pages, ⧉ Close

## Board 33 (33-ithil): Ithil

- [ ] IT mark, Ithil, "Hearth AI · on chris-hearth · brain: Colibri, Ollama when it's away"; pages Talk / Her mind / Brain / Link / Settings
- [ ] TALK: text: You · How did the Mod Manager build go? Ithil · It passed. The controller view now opens b…; buttons A Speak, Y Type, X Stop her
- [ ] HER: Listening · calm · 1,204 memories
- [ ] REMEMBERS FROM TODAY: Remind him after work (6 AM), Mod Manager build passed
- [ ] Hints: A Speak, Y Type, X Stop, B Back, LB RB Pages, ⧉ Close

## Board 34 (34-beacon): Beacon

- [ ] BE mark, Beacon, "Battle for Middle-earth and the strategy classics, on Linux"; pages Games / Mods / Multiplayer / Settings
- [ ] GAMES: The Rise of the Witch-king, Battle for Middle-earth II, Age of the Ring, Battle for Middle-earth, LOTR Conquest, Universe at War
- [ ] THE RISE OF THE WITCH-KING: Mod, Screen, Online; buttons A Play, X Mods
- [ ] Hints: A Play, X Mods, Y Online, B Back, LB RB Pages, ⧉ Close

## Board 35 (35-usb-maker): Hearth USB maker

As built: A Make the USB goes on to the erase confirmation (hold A), as every USB the maker writes does; a single press never erases a drive.

- [x] US mark, Hearth USB maker, "Make a Hearth OS or Recovery USB from this PC"; pages Make a USB / Check one / Help — hosts/hearth-disks/ui/index.html: "<span class=\"tvmark\">US</span>"
- [x] 1 · WHAT GOES ON IT: Hearth OS installer, Recovery USB — hosts/hearth-disks/ui/index.html: "1 · What goes on it"
- [x] 2 · WHICH USB: SanDisk Ultra 64 GB, Kingston DataTraveler 16 GB — hosts/hearth-disks/ui/index.html: "2 · Which USB"
- [x] 3 · MAKE IT: text: Everything on the SanDisk Ultra 64 GB is erased. The file is checked against hearthos.fun'…; buttons A Make the USB, X Change — hosts/hearth-disks/ui/index.html: "3 · Make it"
- [x] Hints: A Pick, X Change, Y Help, B Back, LB RB Pages, ⧉ Close — hosts/hearth-disks/ui/index.html: "[['A', 'Pick'], ['X', 'Change'], ['Y', 'Help'], ['B', 'Back']]"

## Board 36 (36-harvest): Hearth Harvest

- [ ] HV mark, Hearth Harvest, "Save pictures and videos from your chats and feeds"; pages Sources / Downloads / Rules / Accounts
- [ ] SOURCES: Telegram · Truck builds, Discord · Hearth Organization, X · @hearthos, Facebook · Chevy 2500 group
- [ ] DOWNLOADING: Skip what you already have, Videos too; buttons A Pause, X Open folder
- [ ] Hints: A Start / pause, X Folder, Y Add, B Back, LB RB Pages, ⧉ Close

## Board 37 (37-cad): Hearth CAD

- [ ] 3D mark, Hearth CAD, "Design for your printer · Anycubic Chiron"; pages Design / Shapes / Slice / Print
- [ ] CENTER CONSOLE CUP HOLDER: STICK: TURN · RIGHT STICK: MOVE · LT RT: ZOOM
- [ ] PICKED: CUP: Width, Height, Wall, Hollow
- [ ] SLICE: Printer, Time; buttons A Slice, X Shapes
- [ ] Hints: A Pick, ◀ ▶ Size, X Shapes, Y Slice, B Back, LB RB Pages, ⧉ Close

## Board 38 (38-buddy): Hearth Buddy

- [ ] BU mark, Hearth Buddy, "Your desktop pet · from a photo"; pages Buddies / What it does / Make one / Settings
- [ ] YOUR BUDDIES: Rex, Pixel, Make one
- [ ] REX: Walks around, Sits on windows, Size, Hides in games; buttons A Show Rex, X Put to sleep
- [ ] Hints: A Show, X Sleep, Y Make one, B Back, LB RB Pages, ⧉ Close
