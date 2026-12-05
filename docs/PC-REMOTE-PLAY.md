# Hearth PC Remote Play

A Hearth Store app (`hosts/pc-remote-play`, program `hearth-pc-remote-play`, GPL-3.0-or-later) that plays your own
PCs from your laptop or the ROG Ally, at home or away, the way Moonlight does, made to fit Hearth (the owner, Dec 3,
2026: "make our own version then, that fits our needs"; mockups approved: "looks amazing lets do it"). Mockups:
`docs/mockups/pc-remote-play`, checklist `docs/mockups/checklists/pc-remote-play.md`. Never built in (red flag 15):
people Get it from the Hearth Store; it updates there, main and test (quick-update.yml, `hearth-pc-remote-play`).

## How it works

- **Your PCs** come from Hearth Link (`status`): your Tailscale devices are paired by themselves; family members' PCs
  show when they let you play. A PC's remote play is its Sunshine (`peer.remote`: on, running, its address, its card).
- **No PIN for your own PCs, ever** (the owner, Dec 5: "i dont want any pins for connections to my own PCs"): the
  first time, the app makes this device's own key and a random PIN, starts Moonlight's pairing with that PC's
  Sunshine and hands the PIN over through Hearth Link (`peer.remote.pin`), never shown or logged. A PC picked under
  its Tailscale name is matched to its Hearth Link self (by name, its remote play's address or its number), waiting up
  to 75 seconds for Hearth Link to pair a new one; if Hearth Link can't hand it over, the app says why with Try again,
  and still shows no PIN. Only a family member's PC that won't take it over Hearth Link shows the PIN to type there.
  The keys are kept in `~/.local/share/nimbus/pc-remote-play/<pc>/`, readable only by you.
- **Games** are that PC's installed games through Hearth Link (`games`, with Steam's play time); Play streams Sunshine's
  Desktop and Hearth Link starts the game there (`peer.launch` → `family.launch`: Steam, Epic, GOG). Desktop and Steam
  Big Picture are Sunshine's own entries.
- **The stream** is Moonlight's own core (moonlight-common-c through moonlight-common-rust, pinned to one commit): the
  picture through GStreamer, decoded on the graphics card (VA-API) and scaled there, a late frame dropped, never
  queued; the sound to PipeWire; the controller (spad.rs) straight to the PC; keys, mouse and touch from the window.
- **Away from home** it lowers itself (1080p 60, up to 30 Mbps) unless you turn that off; Play at full quality skips it.
- **This PC** (Settings): Let my devices play on this PC is Settings › Remote play's own switch
  (`hearth-remote-desktop set on`); Turn its screen off while I play (`screenOff`) puts the screens to standby the
  screen's own way (DDC/CI for monitors, HDMI-CEC for a TV) while your own device streams, and back at the end.
- **Can't reach a PC** checks each step (Tailscale here, the PC on Tailscale, awake, remote play on) and offers the fix:
  Try waking it, Check again, Send logs, and for a family member's PC, Message them (`peer.note`: a notification on
  their devices that are on).

## Settings

`~/.config/nimbus/pc-remote-play.json` through `settings_file.rs` (red flag 9): written only when you change one, merged,
atomic, a `.bak` kept, never over a file that didn't read.

## Built and tested

`.github/workflows/pc-remote-play.yml` (Debian trixie): the build, `cargo test`, and every page pictured on a headless
screen against CI's stand-in (`tests/fixtures/prp.json`).
