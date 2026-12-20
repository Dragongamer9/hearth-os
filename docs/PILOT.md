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
   ChatGPT can do either too (the owner, Dec 20, 2026: GPT does everything Claude does): `brain::chatgpt` asks Codex on
   this PC (`codex exec`, read-only sandbox, `--output-schema` with Pilot's own answer shape, the screen picture with
   `-i`), on the person's own ChatGPT plan, so there's no key; Pilot still does the steps and asks before risky ones.
   Games' coach stays Claude.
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

## The game brain (real time play)

NVIDIA's NitroGen (huggingface.co/nvidia/NitroGen, its code github.com/MineDojo/NitroGen; the owner, Dec 16: "Use
NitroGen"). It isn't part of the Store app: the person gets it in Settings › Game brain (Hearth Pilot's, or either
Settings app), after NVIDIA's license is shown (non-commercial use only) and they press Agree and download. About 2 GB
of model and about 3 GB of PyTorch, all in `~/.local/share/hearth/pilot/brain`, downloaded as a job of its own
(`systemd-run --user`, low priority) that Cancel stops and Remove deletes. Every file is pinned: the model and the
code by commit, each checked by its SHA-256 before it's used; the code is unpacked, never installed with its setup.

- `nitro.rs`: the download and its checks (`hearth-pilot brain-get`, `brain-state`, `brain-start`, `brain-cancel`,
  `brain-remove`), the state checked live (downloaded, downloading, not downloaded, or why it can't run: NVIDIA's
  driver off, an AMD card or none), the pictures of the game (grim, 256 x 256, Pilot's own panels cut out), and
  NitroGen's buttons put on Pilot's controller (menus, Start and Guide are never pressed).
- `nitro.py` (built into hearth-pilot, run by the brain's own Python): loads the model on the graphics card and
  answers on a socket only this user can open; nothing listens on the network and nothing is unpickled.
- `game.rs` › `real_time`: one thread looks and plans (16 moves, 1/60 s each), the controller is pressed 30 times a
  second from the newest plan, and Claude Haiku looks every 5 s as the coach that says when it's done. Touching your
  controller takes over, as in turn by turn. Desktop Mode only for now (it needs grim).
- CI (`hearth-apps-rust.yml` › pilot-brain) downloads the real model, checks every file and plans moves from a
  picture, on the processor (CI has no graphics card).

## Starting before you let go

The owner, Dec 16, 2026: start early, safe steps only. While you talk, the screen is read and the Claude sign-in made
ready, and the live words are heard every second. Once the words for a safe step have settled (heard the same twice,
or you paused after them), it's done at once: opening or switching to an app, scrolling, the volume a step, moving the
window in front, the green numbers (`reflex::early_ok`). Closing, typing, keys, pressing, stop, undo and again wait
until you let go, and sending, deleting and buying are never quick commands at all. When you let go, what you said
after the early step is what's left (`reflex::after_early`): nothing ("open Firefox"), the rest ("open Firefox and
look up the weather"), or all of it when it turned into something else ("open steam settings"; the early step can be
undone).

## Stopping it with your hands, and where things are

Firebox (Mantel's compositor) sees every real key and mouse move: while a job runs, Esc pressed twice or moving your
own mouse stops it at once ("Stopped: you moved the mouse, so it's yours."). Hearth Pilot's own pointer and keys are
virtual, so they never stop it. Firebox also writes where each window is, the screen and each window's process
(`$XDG_RUNTIME_DIR/firebox-windows.json`), so every box lands over its button; a box it can't place isn't used. Hearth's
own apps draw themselves, so each writes its own map of buttons and text boxes while Hearth Pilot runs
(`hosts/hearth-ui/src/appmap.rs`), only when something changes or is touched, never on a timer. Without Firebox (stock
labwc), Esc stops it while the bar listens or asks, as before.

## Files, moved straight

Tidying files by dragging them one by one is slow, so the planner has two steps that don't use the mouse at all:
`list` (what's in a folder, with when each file changed) and `move` (files into a folder, made if needed). Only inside
your home folder, never a hidden folder or one where passwords, keys or sign-ins are kept, and nothing is ever written
over (" (2)" is added). Every move is kept in the job (history.json), so Undo, or saying "undo", puts each file back
exactly and takes away the folders it made while they're empty, with no AI (`files.rs`).

## The wake word

Off unless you turn it on (Settings › Hearth Pilot › Talk with › Wake word, in the app and in both Settings apps).
Then saying "Pilot" (or "Hey Pilot") makes it listen, and "Pilot, open Steam" does it straight away. While it's on, the
bar keeps the microphone open and checks how loud it is four times a second; only when someone speaks is that bit
written down, on this PC, by the quick hearing model, and only to see whether it starts with "Pilot". The bits are
deleted at once and nothing is sent anywhere. It's quiet while Hearth Pilot is listening, working or asking.
Turning it on adds `~/.config/autostart/hearth-pilot.desktop`, so it's there after you sign in (Task Manager ›
Startup lists it); turning it off takes that file away (`wake.rs`, `hearth-pilot wake-sync`).

## On a handheld, in Game Mode

Steam Game Mode can't draw Hearth Pilot's bar over a game, so there Hearth Pilot runs without it (`bar.rs`, headless)
and keeps a small file in the runtime folder saying what it's doing (`hearth-pilot-now.json`, `engine.rs` now_file).
The Hearth Pilot Decky plugin (`hosts/decky-hearth-pilot`, board "hh") is its face there: in the Quick Access panel
(the … button) it shows the speed, "heard on this device", a big button to talk (press A on it; Stop while it works),
three things to try, what it did last (from history.json, with its time and "no AI"), the ask card's Yes and No, and
"Take over: touch the sticks". It reads that file only while the panel is open, twice a second, and only while Hearth
Pilot answers on its socket. When the plugin loads it starts Hearth Pilot, so holding View + Guide works without
opening the panel first (only when the app is installed and On a controller is on). The plugin never hears, sees or
sends anything itself; without the Hearth Pilot app it says to get it from the Hearth Store. It reaches devices
through the plugins release as a new plugin people choose to install (docs/PLUGIN-UPDATES.md), never built in.
