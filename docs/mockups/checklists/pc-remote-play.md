# Hearth PC Remote Play (approved Dec 3, 2026)

The owner, Dec 3, after Moonlight kept asking for a PIN: "make our own version then, that fits our needs" (first for
Hearth PCs and the Ally); on the boards: "looks amazing lets do it". Sources: hearth-workspace
`hearth/mockups/2026-12-03-pc-remote-play`. A Hearth Store app (hosts/pc-remote-play, Rust, GPL-3.0: Moonlight's
streaming core through moonlight-common-rust), never built in (red flag 15).

Mockups: pc-remote-play/1-my-pcs.png, pc-remote-play/2-games.png, pc-remote-play/3-connecting.png, pc-remote-play/4-streaming.png, pc-remote-play/5-settings.png, pc-remote-play/6-cant-reach.png, pc-remote-play/g1-ally-pcs.png, pc-remote-play/g2-ally-games.png, pc-remote-play/g3-ally-quick-menu.png
Release: next

## Everywhere
- [x] Title bar "Hearth PC Remote Play · Hearth"; the sidebar: My PCs (count), Games, Settings — hosts/pc-remote-play/src/desk.rs: "one(t6(\"Hearth PC Remote Play\", 17.0, TX))"
- [x] The sidebar's foot: your Tailscale account, the PC and its state, "From the Hearth Store · open source (GPL-3.0), built on Moonlight's streaming core" — hosts/pc-remote-play/src/desk.rs: "From the Hearth Store · open source (GPL-3.0), built on Moonlight's streaming core"
- [x] Controller hints along the bottom; LB RB move between PCs / Games / Settings — hosts/pc-remote-play/src/desk.rs: "hint(&[\"LB\", \"RB\"], \"PCs / Games / Settings\", 16.0)"
- [x] Works with Sunshine on your PCs; no PIN between your own devices (Hearth Link pairs it) — hosts/pc-remote-play/src/host.rs: "link::send_pin(&target, &pin_text, &me2)"
- [x] In the Hearth Store (main and test), updated from it (red flag 13); never built in (red flag 15) — .github/workflows/quick-update.yml: "\"hearth-pc-remote-play\": \"Hearth PC Remote Play\""

## 1. My PCs
- [x] Title, the "on · away from home" chip, the line about pairing by themselves (Hearth Link where the board says Tailscale: the owner, Dec 5, 2026, Remote play rides on Hearth Link and needs no Tailscale) — hosts/pc-remote-play/src/desk.rs: "\"Your Hearth PCs, linked by Hearth Link. No PIN, no Tailscale, no router settings: the same at home or away.\""
- [x] The picked PC's card: picture, name, what it is, chips (On / Sleeping / Offline, Direct · ms, its best picture, its games count) — hosts/pc-remote-play/src/desk.rs: "Some(ms) => format!(\"{path} · {ms} ms\")"
- [x] Play, Desktop, Steam Big Picture; "Last played: … Play picks up where you left off" — hosts/pc-remote-play/src/desk.rs: "Play picks up where you left off."
- [x] Your other PCs: each with what it is, status chip; this device says "You're on it"; Wake for a sleeping one — hosts/pc-remote-play/src/desk.rs: "\"Off at the wall, or not on the internet\""
- [x] Right now: where you are (home / away, network, speed), the quality picked, "Only your own devices" — hosts/pc-remote-play/src/desk.rs: "about **{m} Mbps** down from the PC"
- [x] Hints: A Play, X Desktop, Y Games, ☰ Settings — hosts/pc-remote-play/src/desk.rs: "hint(&[\"☰\"], \"Settings\", 16.0)"

## 2. Games
- [x] "<PC>'s games", Sort and Search, store chips with counts (All, Steam, Epic, GOG, Retro, Played this week) — hosts/pc-remote-play/src/desk.rs: "(\"week\", \"Played this week\")"
- [x] The games as tiles with their art, store and when last played; the picked one ringed — hosts/pc-remote-play/src/desk.rs: "pub fn tile<"
- [x] The panel: big art, name, store, hours played, last played; How it plays from here (quality, controller, the PC's screen dark) — hosts/pc-remote-play/src/desk.rs: "\"How it plays from here\""
- [x] Play and Play at full quality — hosts/pc-remote-play/src/desk.rs: "\"Play at full quality\""
- [x] Hints: A Play, X Full quality, Y Search, B Back — hosts/pc-remote-play/src/desk.rs: "hint(&[\"X\"], \"Full quality\", 16.0)"

## 3. Connecting
- [x] "Starting <game> on <PC>", home / away and the path — hosts/pc-remote-play/src/desk.rs: "format!(\"Starting {} on {}\", c.game, c.pc)"
- [x] Steps: found it (direct or relay, ms), your own device: no PIN, starting the game (progress), picture on (size, fps, format) — hosts/pc-remote-play/src/desk.rs: "\"Your own device: no PIN\""
- [x] Cancel; wakes a sleeping PC first — hosts/pc-remote-play/src/stream.rs: "link::wake(&ask.id)"

## 4. Streaming
- [x] The picture full screen, decoded on the graphics card — hosts/pc-remote-play/src/stream.rs: "decodebin ! queue max-size-buffers=1 leaky=downstream"
- [x] The bar: PC · game, home / away and path; ms and signal bars; size, fps, bitrate, format — hosts/pc-remote-play/src/desk.rs: "format!(\"Away from home · {}\", s.path().to_lowercase())"
- [x] Quality: Auto / Sharper / Smoother — hosts/pc-remote-play/src/main.rs: "Msg::Quality(q) =>"
- [x] Keyboard, Mouse, Mic, Stats, leave full screen, End — hosts/pc-remote-play/src/desk.rs: "flat(G::Mic, \"Mic\", a.prefs.mic, Msg::MicToggle)"
- [x] Stats: round trip, picture, bitrate, dropped frames, decoding, path — hosts/pc-remote-play/src/desk.rs: "line(\"Dropped frames\""
- [x] "Hold Guide or press Ctrl+Alt+Shift+Q for this bar", the bar hides by itself — hosts/pc-remote-play/src/desk.rs: "\"The bar hides by itself in 3 seconds\""

## 5. Settings
- [x] Picture: size (match this screen), frame rate, quality, HDR, video format — hosts/pc-remote-play/src/desk.rs: "\"Picture size\", \"Match this screen: 1920 × 1080 on the laptop, 1280 × 800 on the Ally\""
- [x] Away from home: lower it by itself, ask first on a phone's hotspot — hosts/pc-remote-play/src/desk.rs: "\"Ask first on a phone's hotspot\""
- [x] Controls and sound: controller, mouse for the desktop, sound, send my microphone — hosts/pc-remote-play/src/desk.rs: "\"Send my microphone\""
- [x] This PC: let my devices play on this PC (Sunshine, own devices only), turn its screen off while I play — hosts/pc-remote-play/src/desk.rs: "\"Turn its screen off while I play\""
- [x] "Saved as you change them. Hearth never changes these by itself." (settings_file.rs) — hosts/pc-remote-play/src/prefs.rs: "settings_file::merge_json(file, &m)"

## 6. Can't reach a PC
- [x] Each step checked with its result (Hearth Link here and the PC paired with it, or Tailscale here and the PC on Tailscale for a PC that's only on Tailscale; awake / wake, let my devices play) — hosts/pc-remote-play/src/main.rs: "\"Hearth Link on here\""
- [x] The step that needs you, with its fix (Try waking it) — hosts/pc-remote-play/src/desk.rs: "\"Try waking it\""
- [x] Check again, Send logs, Message <person> — hosts/pc-remote-play/src/main.rs: "link::note(&id, &text)"

## Ally
- [x] g1: PCs tabs (LB PCs / Games / Settings RB), the PC's card with Play, Desktop, Steam Big Picture, the others below — hosts/pc-remote-play/src/ally.rs: "[(\"PCs\", Page::Pcs), (\"Games\", Page::Games), (\"Settings\", Page::Settings)]"
- [x] g2: games grid with store chips — hosts/pc-remote-play/src/ally.rs: "tile(a, g, 298.0, 150.0"
- [x] g3: quick menu while streaming (hold Guide): quality, keyboard, touch as a mouse, stats on screen, End (the game keeps running) — hosts/pc-remote-play/src/ally.rs: "\"End (the game keeps running on the PC)\""
