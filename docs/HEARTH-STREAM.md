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
  for a new full frame when it loses one, and the host lowers the bitrate by itself when the link is slow.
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
