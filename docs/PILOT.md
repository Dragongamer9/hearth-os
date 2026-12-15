# Hearth Pilot

Tell your PC what to do, and watch it do it; it plays single-player games too. The owner, Dec 15, 2026: "could we
make somthing like the skydive tool? Open ai just released"; "I want it to be faster and be its own dedicated app"; "I
also want to give it the ability to play games ect"; "Build it as Hearth Pilot"; "Needs to be. Blazing fast".
Approved boards: `docs/mockups/hearth-pilot/`, every part in `docs/mockups/checklists/hearth-pilot.md`. Research and
the speed plan: hearth-workspace `hearth/research/2026-12-15-voice-control-speed`.

How it ships (red flags 13, 14, 15, 24): a Hearth Store app people Get (`hearth-pilot`, in quick-update.yml main and
test; in STORE_ONLY_APPS, never built in), with its own section under Hearth in both Settings apps
(`cats/pilot.rs`, `SetHearthPilot.qml`). Super+Space comes with Mantel's Store part: `hearth-system labwc-config`
sends it through `shell/hearth-pilot-key`, which talks to Hearth Pilot when it's there and its switch is on, and opens
the launcher otherwise, as before. No Hearth OS release is needed.

## Why it's fast

Most steps never look at a picture and many never reach an AI:

1. **Quick commands, no AI** (`reflex.rs`): "close this", "volume down", "press 12", "copy", "open Steam", "do it
   again" are matched on the words and done at once.
2. **Reading the screen, not looking at it** (`see.rs`, `see.py`): what apps say about their buttons (the screen
   reader tree) becomes a short numbered text list. Buttons are pressed straight through the app, so no mouse moves
   and nothing is guessed. Only what isn't in the tree is found in a picture (amber).
3. **One plan, then steps** (`brain.rs`): a bigger job gets one plan from Claude Opus 5.5 in fast mode; each step after
   that goes to Claude Haiku 5.5 with the text list. Ithil on this PC can do either, without pictures.
4. **Heard on this PC** (`voice.rs`): whisper.cpp, Quick (tiny.en) or Most accurate (base.en), downloaded and checked
   on first use; the speech engine is built once on the PC. Nothing you say leaves it.

When it does need the mouse and keyboard it uses Hearth Helper's own tools (a virtual mouse, keys through wtype,
windows through Mantel), with the orange frame while it has them. Games get a virtual Xbox controller (`pad.rs`).

## The parts

- `engine.rs`: one engine for everything (listening, planning, steps, asking, playing), sending the bar a snapshot of
  what's happening. `bar.rs`: the voice bar, side panel, orange frame, green numbers and the ask card, as layer-shell
  overlays. `link.rs`: the commands (`talk`, `talk-end`, `stop`, `do`, `answer`, `play`, `numbers`) through a socket
  in the runtime folder; any command starts the bar if it isn't running.
- `act.rs`: doing a step, and the line every risky step stops at (sending, deleting for good, buying, passwords and
  sign-ins, system settings, installing). It always asks; nothing it reads on a page can tell it what to do.
- `game.rs`, `pad.rs`: the games on this PC (Steam's list), each one's level (online games with other people: menus
  and settings only), turn by turn play with Claude looking between moves, and moves you teach it, replayed exactly.
- `window.rs`: the app (Home, Games, Settings). `history.rs`: what it did, with Undo, Replay and Do it again.
- `prefs.rs`: `~/.config/nimbus/pilot.json`, written only by merging (red flag 9). The Claude key is kept in the
  keyring, never in a file; `ant auth login` works too. Claude's API is paid per use, separate from a Claude plan.

## Not built yet

What the checklist still has open: Esc twice anywhere and moving your own mouse to stop it, starting on the first
words, the "What Hearth Pilot gets" panel, an app map for Hearth's own apps, the wake word, the game brain for real
time play, exact Undo for files, game pictures, and the handheld Game Mode panel.
