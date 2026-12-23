# Hearth Stream: Hearth's own game streaming (in place of Sunshine and Moonlight)

Status: **approved; first part built** (Dec 10, 2026): Desktop Mode end to end in CI. Needs both PCs' Hearth Link
and PC Remote Play from the Store, then a try on the owner's PCs.

The owner: "moonlight and sunshine were getting rid of" (Dec 9), "remember we are getting rid of sunshine and
moonlight" and "work on it now and get it out" (Dec 10). Research: hearth-workspace issue #10 (Part C) and
`hearth/research/2026-12-09-remote-play-pairing-empty-answer`.

## What it is, in plain words

Two halves, both Hearth Store parts:

- **The host** (`hearth-stream-host`, on the PC being played): captures the screen and the sound, encodes them on the
  graphics card, sends them, and takes the controller, mouse and keyboard back. It replaces Sunshine.
- **The player** is Hearth PC Remote Play itself: its Moonlight core is replaced by Hearth Stream's. It replaces
  Moonlight.

They talk over **Hearth Link's own connection** (the one PC Remote Play already uses): end-to-end encrypted, direct
or through Hearth Link's relay, at home or away, no ports to open, no Tailscale.

## What it fixes (each one a problem we had with Sunshine)

| Problem with Sunshine and Moonlight | Hearth Stream |
|---|---|
| PIN pairing; the Dec 5 and Dec 9 "empty answer" | No pairing step at all: Hearth Link already knows the device is yours (or family's, if you allowed it) |
| Each device paired again under a new name ("laptop", "laptop", "laptop") | A device is its Hearth Link id, once |
| Streams whatever screen Sunshine picks (not the TV) | Streams the screen Hearth's own screen settings name |
| A setting change needs Sunshine restarted | Settings apply to the next stream, no restart |
| A request held open waiting for a second step | One question, one answer; nothing waits on a PIN |
| Errors in Moonlight's words (`NoRootNode`) | Each error names the step: reaching the PC, starting, the picture, the sound, the controls |
| Sunshine's own login and password on every PC | None: nothing to sign in to |
| A second program to keep running, crash and restart | Starts when a stream starts, ends when it ends; uses nothing at rest |

## How it works

```
 the PC being played                                   the device playing
 ┌──────────────────────────────────┐                  ┌───────────────────────────────┐
 │ screen ─ capture ─ encode (GPU) ─┼── video ──┐      │                               │
 │ sound  ─ capture ─ Opus ─────────┼── sound ──┤      │ PC Remote Play                │
 │                                  │           ├ Hearth Link ┤  decode (GPU) ─ picture │
 │ virtual controller/mouse/keys ◄──┼── input ──┤ (encrypted, │  sound ─ speakers       │
 │ (uinput)                         │           │  direct or  │  controller/mouse/keys  │
 │ hearth-stream-host               │  control ─┘  relay)     │                         │
 └──────────────────────────────────┘                  └───────────────────────────────┘
```

- **Capture** (C4 in the research):
  - Game Mode (gamescope): gamescope's own PipeWire picture, the way Steam's Remote Play takes it. No prompt.
  - Desktop Mode (labwc, Mantel): the compositor's screen copy (ext-image-copy-capture, wlr-screencopy before it),
    the screen Settings › Display names. No prompt (it's Hearth's own compositor setup).
  - Frames stay on the graphics card (DMA-BUF) from capture to encoder.
- **Encode**: through GStreamer, which PC Remote Play already uses to decode: NVIDIA's encoder on NVIDIA (your
  RTX 5070), VA-API on AMD and Intel (the laptop, the Ally, the Legion Go). H.265 first (best picture
  for the bitrate on all of them), H.264 as the fallback, AV1 where both ends can. Low-latency settings only (no
  B-frames, intra refresh, a new full frame the moment one is lost).
- **Sound**: the PC's default output, Opus, stereo first (5.1 later).
- **Sending**: video and sound as Hearth Link datagrams (no waiting on lost packets) with a little forward error
  correction (written from scratch, MIT/BSD pieces only); input and control on one reliable stream. The player asks
  for a new full frame when it loses one, and the host lowers the bitrate by itself when the link is slow (hosts/hearth-stream/src/rate.rs: a fifth less when more than one picture in twenty is lost, and after 5 clean seconds back up in growing steps, all the way in under a minute).
- **Input**: a virtual controller (Xbox-style, rumble back), mouse and keyboard on the host through uinput. Touch from
  a handheld as mouse.
- **Starting a game**: "Desktop" or a game from the PC's own library (Steam, Epic, GOG), as PC Remote Play does now.
- **Who may connect**: your own devices; family only if that PC allows it (Settings › Remote play & desktop, as now);
  nobody else. The PC shows who is connected and can end it.

## Written from scratch (licences)

Sunshine and Moonlight's code is GPL-3: Hearth Stream copies none of it and doesn't speak their protocol. It's a new,
smaller protocol of our own on top of Hearth Link (research C3). GStreamer (LGPL, used as a library as PC Remote Play
does now) and MIT/BSD pieces only.

## How it ships (red flags 13, 14, 15)

- `hearth-stream-host`: a new Store part (Rust), installed with PC Remote Play's "Let my devices play on this PC" or
  Settings › Remote play & desktop. Not built into the image.
- PC Remote Play: a Store update; it uses Hearth Stream when the PC has it and Sunshine when it doesn't, until you've
  tried it on your PCs. Then Sunshine, Moonlight, the PIN pages and Sunshine's login go (a Store update; the image at
  the next ISO).
- Settings › Remote play & desktop (its own Hearth section, both Settings apps): who may play, which screen, quality
  (Auto, or a bitrate cap), and Stop.
- No restart needed for either.

## Order of building

1. The protocol and the transport over Hearth Link (with tests that run in CI).
2. Desktop Mode capture + NVIDIA and VA-API encode + the player's decode: a picture end to end.
3. Sound, input (controller, mouse, keyboard), the PC's "who's connected".
4. Game Mode capture (gamescope), starting games, quality that follows the link.
5. Settings pages, CI pictures beside the mockups, then the owner tries it on his PCs.
6. Sunshine and Moonlight taken out.

## The owner's answers (Dec 10, 2026)

1. **First release: Desktop Mode first.** A picture, sound and controls to your PCs' desktops; Game Mode (gamescope)
   in the next update.
2. **Family and friends: Hearth devices, and a web page too.** Hearth PC Remote Play first; then a link that plays
   in their browser (built after the Hearth player works).

## What each PC has (checked on chris-hearth, Dec 10)

GStreamer with NVIDIA's encoders (nvh265enc, nvh264enc, nvav1enc), Opus and PipeWire: yes. wf-recorder and ffmpeg:
not installed, so Desktop Mode capture is Hearth Stream's own (labwc's screen copy, read directly), not a helper
program. gpu-screen-recorder couldn't list screens from a service. VA-API encoders (AMD, Intel): checked on those PCs
when they host.

## Latency (as quick as Moonlight and Sunshine)

The owner (Dec 12, 2026): "the PC Remote Play app still feels super and I mean super laggy compared to Moonlight and
Sunshine, ours needs to be on par or be better than theirs." What made it slow, and what each part does now:

| Stage | Before | Now |
|---|---|---|
| Encoding (host) | a whole picture every 2 s (about ten frames' worth of data at once, late every time), the encoder's own buffer size | Sunshine's setup: P1 with the ultra-low-latency tune (VA-API: fastest target usage), CBR with a **one-frame** buffer (VBV / CPB), an endless GOP (a whole picture only when the player asks, after a loss), no B-frames, no look-ahead (encode.rs `settings`) |
| Queues (host) | up to 2 raw frames waiting to be encoded and 8 encoded ones waiting to be sent | 1 raw frame (the newest; older ones are dropped) and never more than 2 encoded (never dropped: a dropped P-frame breaks the picture) |
| The screen (host) | the NVIDIA desktop's 24-bit pixels copied, then converted again on the CPU (videoconvert) | widened to 32-bit in the one copy that's made anyway, four bands at once (capture.rs `widen`) |
| Sending (host) | a big frame's few hundred datagrams all at once into Hearth Link's socket (it holds about a hundred: the rest were lost, and a lost frame costs a whole new picture) | bursts of 48 with a tenth of a millisecond between; Hearth Link's tunnel sockets hold more (moonlight.rs `roomy`); every datagram fits one QUIC packet on any path and the Hearth network's 1,100-byte MTU (no IP fragments; media.rs test) |
| Starting | the first whole picture was often made before the player's first hello, so it waited for the next | a whole picture the moment the player's first hello arrives |
| Decoding (player) | decodebin's defaults (FFmpeg's decoders hold several frames in flight) | a CPU decoder decodes one frame at a time (slice threads); nothing queued; nothing waits for a clock (player.rs) |
| Showing (player) | iced's image widget: a new 8 MB texture uploaded on a background thread for every frame and shown two redraws later (30 to 50 ms) | the picture's own texture, written in the same redraw that shows it (video.rs, the graphics card's path; the image widget only when drawing with the CPU); frames shown without waiting in vsync's queue (`ICED_PRESENT_MODE=no_vsync`; Wayland still shows whole frames) |

**Measured, not guessed.** Every picture datagram carries the host's clock when its frame went into the encoder
(header bytes 18..26); each Pong carries the host's clock (`us`), so the player lines the two clocks up (the shortest
round trip wins, clock.rs); once a second the host sends its own part (`Timing`: reading the screen, encoding,
sending). The player adds the network (from the encoder to its last datagram here), decoding and showing.
**Stats › Latency** shows the total and each stage (both looks); the bar's chip shows the total. An older host (no
clock) shows only what this device measured, and half the round trip for the network: never a made-up total.

**Settings › Lowest latency (match Moonlight)**: off until you turn it on, remembered, never changed by itself.
Moonlight's own stream for the lowest delay: at most 1080p, this screen's frame rate, Moonlight's bitrate (1080p 60:
20 Mbps), HEVC or H.264. Low signal and a format you picked still win. The row shows the latency the last stream
really measured.

**CI** (hearth-stream.yml, e2e job, `hearth-stream-bench.sh`): the real host on a headless desktop with a picture that
moves every frame, and `hearth-stream-bench` (the player's own pipeline, `hearth_stream::player`) timing every stage of
every frame: the settings from before (`HEARTH_STREAM_TUNING=before`) against now, clean and with 2 % of datagrams
dropped. CI has no graphics card (x264 and FFmpeg stand in for NVENC and VA-API) and no network (its own loopback), so
its numbers compare settings; the device's Stats show the real ones.

**Still to do** (next, in order of what they'd save): DMA-BUF capture straight into the encoder (no copy of the screen
through the CPU at all, as Sunshine's KMS capture), Hearth Link's QUIC carrying the picture with a congestion
controller made for live video, and the decoder's frames handed to the screen without leaving the graphics card.

## Playing on the TV and the truck

The owner (Dec 10, 2026): "Also want the ability to Stream to it in the PC remote app like i can do on all my PCs",
"it" being Hearth TV. Built on `feature/tv-stream`; needs testing on the TV.

**What you do.** In PC Remote Play, My PCs has **Your TV**: each of your Hearth TVs (a Hearth Link device that says
it's a TV, `kind: "tv"`, and is yours). For a TV that's on there's **Play <the picked PC>** and, when this device lets
your devices play on it (Settings › This PC), **Play this PC**. The TV comes to the front and plays that PC full
screen; the TV's remote or a controller plays it. A TV that's off says to turn it on and open Hearth TV (no button that
can't work). The same section is on the Game Mode pages, reachable with the controller (A on a focused button).

**How it works.** The TV is the player; PC Remote Play only tells it which PC:

```
 PC Remote Play ── tv.send {peer: TV, stream: {pc}} ──► Hearth Link here ── tv.play {kind: "stream"} ──► Hearth Link on the TV
                                                                                                            │ tv.inbox (every 2 s)
                                                                                                            ▼
 the PC  ◄── moonlight.ask kind "stream" (starts hearth-stream-host) ── moonlight.app.connect ── Hearth TV's player
         ◄══════════════ the session's ports through Hearth Link's tunnel (127.77.x.y on the TV) ══════════════╛
```

- `tv.send {peer, stream: {pc}}` (hosts/hearth-link/src/tv.rs): `pc` is one of your own PCs, or this device itself
  (empty or "me"). The item `{kind: "stream", title: <PC's name>, stream: {pc}}` goes to the TV as Send to TV's other
  items do (`tv.play`, only from your own devices: family.rs). The TV's Hearth Link checks the PC is one of the TV's
  own devices too, then keeps it for Hearth TV (`tv.inbox`).
- Hearth TV (`SendToTv.kt`) opens `StreamActivity` for it. Its player (`hosts/android-shared/hearth-stream`) speaks exactly
  PC Remote Play's protocol (hs.rs): `moonlight.app.connect {id, kind: "stream"}` on the TV's own Hearth Link (the
  PC starts its host; the session's ports open on the TV at that PC's 127.77.x.y), then the control stream: Hello
  (1920×1080, 60 fps, 20 Mbps, the codecs the TV's chip decodes: HEVC first when it has a hardware HEVC decoder, then
  H.264, stereo) → Ready (or Fail with its step), hello datagrams every half second on base+9 and base+11, Stats and
  Ping every second, Keyframe after a lost picture (at most twice a second), Bye at the end.
  - `HsMedia.kt` is media.rs's Assembler in Kotlin, with Reed-Solomon (`ReedSolomon.kt`, written from scratch to the
    same field and matrix as the host's reed-solomon-erasure: polynomial 29, Vandermonde made systematic). Both sides'
    tests check the same parity and header bytes, so a lost datagram is rebuilt the same way on the TV.
  - The picture: MediaCodec onto a SurfaceView in low-latency mode (`KEY_LOW_LATENCY` on Android 11+, the chips' own
    switches where they have them); a picture that's late or lost waits for the next whole one.
  - The sound: Opus through MediaCodec into a low-latency AudioTrack. A TV that can't decode it still plays the
    picture and says so.
- **Controls.** The remote's ▲▼◀▶ are the controller's D-pad, OK is A, a tap on Back is B. Holding Back (or ☰ on the
  remote, or Select + Start on a controller) opens the menu: Keep playing, End stream. A controller's buttons, sticks,
  triggers and D-pad are its own (Pad); a keyboard types on the PC (Android's scan codes are Linux's key codes); a mouse
  or a finger moves the PC's pointer. Volume, Home and power stay the TV's. The PC's rumble goes to the controller.
- **Steps and errors.** While it connects the TV shows each step: Reaching <PC>, Starting Hearth Stream on <PC>, The
  picture, The sound, The controls. A step that fails says what went wrong in plain words (Hearth Link's or the
  host's own) with **Try again** and **Back**; no picture in 20 seconds is said, not a spinner. The sound or the
  controls failing while it plays is said for a few seconds and it plays on.
- Nothing plays behind another app: leaving the stream (End stream, Home) sends Bye and closes Hearth Link's
  connection. Hearth TV's page can start it too (`Bridge.streamPc(id, name)`), for a Play button on the TV itself.

**One player, two apps.** The player is shared code, `hosts/android-shared/hearth-stream` (package
`dev.hearthos.stream`: HsProto, HsMedia, ReedSolomon, PadMap, TouchMap, HsSession and the window, HsPlayerActivity,
with their tests). Hearth TV and Hearth Truck each add it to their own build (a second source folder in Gradle, so
their CI runs its tests too) and have a two-line `StreamActivity` that says which Hearth Link is theirs and what the
device is called ("on this TV", "on this truck"). A fix to the player is made once and goes into both.

**Touch** (the truck's head unit, a TV with touch): the picture is the PC's mouse (`TouchMap`): a tap clicks where you
tapped, a finger that moves drags, a finger held still for 0.6 s right-clicks, two fingers up or down scroll, a quick
two-finger tap right-clicks. A small ⋯ button at the top opens the menu (Keep playing, End stream) on a touch screen.

### The truck

The owner (Dec 11, 2026): "i also want the Hearth truck to be able to do it as well". Built on
`feature/truck-stream` (Hearth Truck lives on `feature/hearth-truck`; this branch is that plus `feature/tv-stream`).

- **Hearth Link in Hearth Truck.** The APK carries Hearth Link for Android (built by hearth-truck.yml, as Hearth TV's
  is), run by the app with `HEARTH_LINK_KIND=truck` and edition "Hearth Truck". `truck` is a new Hearth Link kind
  (discovery.rs KINDS), so your PCs list it as the truck, never as a PC to play.
- **Pairing**: Hearth Truck › Laptop › Hearth Stream › Pair a PC shows a 6-digit code to type on the PC (Hearth Link ›
  Add a device), or types the PC's code. Your paired PCs are listed there with Play (on) or why not (off), checked live.
- **From PC Remote Play**: My PCs › **Your truck** (or "Your TV and truck") › Play <PC> / Play this PC. The truck's
  Hearth Link takes `tv.play` only for a PC to play (`plays_here` in tv.rs; links, files and shows stay the TV's), and
  Hearth Truck reads `tv.inbox` every 2 seconds while it runs and opens the player. A truck that's off says to start
  the truck and open Hearth Truck; an older Hearth Truck is told apart ("needs Hearth Truck's update").
- **Playing**: the same player as the TV's; touch is the mouse (above), a controller paired to the head unit is the
  PC's controller, the sound plays through the head unit's speakers. The screen is portrait: the PC's 16:9 picture is
  fitted to its width.
- The Laptop page's Sunshine card stays for now (until Sunshine and Moonlight are taken out, step 6 above), below
  Hearth Stream.

**How it ships.** Hearth TV's own update (its APK, version from the owner), Hearth Truck's own update (its APK,
Settings › Updates on the truck; version from the owner), Hearth Link's Store update (the PC's, which knows the
`truck` kind and the `stream` item; the TV's and the truck's Hearth Link are inside their APKs), and PC Remote Play's
Store update. An older Hearth TV, Hearth Truck or Hearth Link is told apart and the words say which to update. No Hearth
OS release, no restart.

