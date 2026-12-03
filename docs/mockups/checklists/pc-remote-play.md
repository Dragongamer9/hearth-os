# Hearth PC Remote Play (approved Dec 3, 2026)

The owner, Dec 3, after Moonlight kept asking for a PIN: "make our own version then, that fits our needs" (first for
Hearth PCs and the Ally); on the boards: "looks amazing lets do it". Sources: hearth-workspace
`hearth/mockups/2026-12-03-pc-remote-play`. A Hearth Store app (hosts/pc-remote-play, Rust, GPL-3.0: Moonlight's
streaming core through moonlight-common-rust), never built in (red flag 15).

Mockups: pc-remote-play/1-my-pcs.png, pc-remote-play/2-games.png, pc-remote-play/3-connecting.png,
pc-remote-play/4-streaming.png, pc-remote-play/5-settings.png, pc-remote-play/6-cant-reach.png,
pc-remote-play/g1-ally-pcs.png, pc-remote-play/g2-ally-games.png, pc-remote-play/g3-ally-quick-menu.png
Release: next

## Everywhere
- [ ] Title bar "Hearth PC Remote Play · Hearth"; the sidebar: My PCs (count), Games, Settings
- [ ] The sidebar's foot: your Tailscale account, the PC and its state, "From the Hearth Store · open source (GPL-3.0), built on Moonlight's streaming core"
- [ ] Controller hints along the bottom; LB RB move between PCs / Games / Settings
- [ ] Works with Sunshine on your PCs; no PIN between your own devices (Hearth Link pairs it)
- [ ] In the Hearth Store (main and test), updated from it (red flag 13); never built in (red flag 15)

## 1. My PCs
- [ ] Title, "Tailscale on · away from home" chip, the line about pairing by themselves
- [ ] The picked PC's card: picture, name, what it is, chips (On / Sleeping / Offline, Direct · ms, its best picture, its games count)
- [ ] Play, Desktop, Steam Big Picture; "Last played: … Play picks up where you left off"
- [ ] Your other PCs: each with what it is, status chip; this device says "You're on it"; Wake for a sleeping one
- [ ] Right now: where you are (home / away, network, speed), the quality picked, "Only your own devices"
- [ ] Hints: A Play, X Desktop, Y Games, ☰ Settings

## 2. Games
- [ ] "<PC>'s games", Sort and Search, store chips with counts (All, Steam, Epic, GOG, Retro, Played this week)
- [ ] The games as tiles with their art, store and when last played; the picked one ringed
- [ ] The panel: big art, name, store, hours played, last played; How it plays from here (quality, controller, the PC's screen dark)
- [ ] Play and Play at full quality
- [ ] Hints: A Play, X Full quality, Y Search, B Back

## 3. Connecting
- [ ] "Starting <game> on <PC>", home / away and the path
- [ ] Steps: found it (direct or relay, ms), your own device: no PIN, starting the game (progress), picture on (size, fps, format)
- [ ] Cancel; wakes a sleeping PC first

## 4. Streaming
- [ ] The picture full screen, decoded on the graphics card
- [ ] The bar: PC · game, home / away and path; ms and signal bars; size, fps, bitrate, format
- [ ] Quality: Auto / Sharper / Smoother
- [ ] Keyboard, Mouse, Mic, Stats, leave full screen, End
- [ ] Stats: round trip, picture, bitrate, dropped frames, decoding, path
- [ ] "Hold Guide or press Ctrl+Alt+Shift+Q for this bar", the bar hides by itself

## 5. Settings
- [ ] Picture: size (match this screen), frame rate, quality, HDR, video format
- [ ] Away from home: lower it by itself, ask first on a phone's hotspot
- [ ] Controls and sound: controller, mouse for the desktop, sound, send my microphone
- [ ] This PC: let my devices play on this PC (Sunshine, own devices only), turn its screen off while I play
- [ ] "Saved as you change them. Hearth never changes these by itself." (settings_file.rs)

## 6. Can't reach a PC
- [ ] Each step checked with its result (Tailscale here, the PC on Tailscale, awake / wake, let my devices play)
- [ ] The step that needs you, with its fix (Try waking it)
- [ ] Check again, Send logs, Message <person>

## Ally
- [ ] g1: PCs tabs (LB PCs / Games / Settings RB), the PC's card with Play, Desktop, Steam Big Picture, the others below
- [ ] g2: games grid with store chips
- [ ] g3: quick menu while streaming (hold Guide): quality, keyboard, touch as a mouse, stats on screen, End (the game keeps running)
