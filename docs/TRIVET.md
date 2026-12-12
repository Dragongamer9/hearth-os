# Trivet

Claude, ChatGPT and Grok working together, each in its own real, signed-in web chat (claude.ai, chatgpt.com,
grok.com) inside one window, on the owner's own accounts: their plans, no API keys or bills. A Hearth Store app
(`hosts/hearth-trivet`, program `hearth-trivet`, GPL-3.0-or-later): never built in (red flag 15); people Get it from
the Hearth Store, which updates it, main and test (quick-update.yml, `hearth-trivet`). Approved mockups:
`docs/mockups/trivet` (hearth-workspace `hearth/mockups/2026-12-11-ai-team`), checklist
`docs/mockups/checklists/trivet.md`. Side by side is the main layout; stacked is Settings › Layout.

## How it's made

Tauri 2 on WebKitGTK, the same stack as Hearth Games, with several webviews in one window (`unstable`:
`Window::add_child`): Trivet's own page (`ui/index.html`, `app.js`, the mockup's own styles in `mockup.css` taking
their colours from the person's look and their text from Accessibility › Text size) and the three chats on top of it.
The page measures where each chat goes (`.hole`) and tells Trivet, which puts that chat's webview there; anything the
page draws over a chat (a menu, a dialog) hides that chat while it's open. Each chat has its own web profile
(`~/.local/share/hearth-trivet/profiles/<ai>`): its sign-in stays there on this PC, Trivet never sees a password.

The chats' pages can make one call only, `spot_report` (capabilities/spots.json); Trivet checks it came from that
spot's own site before using it. Trivet's own page makes one call, `call`.

## How a job runs

1. The owner says what he wants in the Team room (or Start a job). The lead (the first spot) gets it as "Trivet job N,
   from <his git name>: …" with the house rules and four plain conventions: `STEP: <name> — <who> — <what>`,
   `HAND TO: <name> — <what>`, `JOB DONE: <one line>`, and `File: <path>` before each code block that is a file.
2. Trivet's script in that page (`ui/spot.js`) types it into the site's own message box and presses its own Send,
   then reads the answer back off the page once it has stopped changing (and the site's stop button is gone).
3. The answer's HAND TO lines become the next hand-offs. Each waits `pause` seconds (shown with Hold in the team
   room), never goes to a chat that's still answering or that the owner has stepped into, and a job stops to ask
   after `maxHandOffs`. An answer with no hand-off goes back to the lead to review; JOB DONE finishes the job.
4. The first time each AI hears of the job it gets the house rules and the conventions too.

Every automated step is shown in the chat: orange "Typed by Trivet · 9:02 pm", "Trivet is reading the answer · N lines
so far", "Read by Trivet · handed to ChatGPT", "Saved to <branch> by Trivet", drawn on a layer of Trivet's own over
the page (the site's own elements are never changed).

### Fair use

These are the sites' consumer chats, used with the owner's own sessions at a person's pace: one message at a time
per chat, at least 8 seconds apart, a visible pause before each hand-off, nothing typed while Trivet starts (a job that
was running when Trivet closed comes back paused), no hidden or background use. Sites may still limit automated use;
when one says its plan's limit is reached, Trivet stops and says so.

## Page readers

`src/readers.json`: for each site, lists of CSS selectors for the message box, Send, Stop, the owner's messages, the
answers, "still writing", what a signed-out page shows, the site's own top bar (hidden in short spots), and its
limit messages. The first that finds something wins. When a site changes and the box can't be found or an answer
can't be read, Trivet stops that hand-off, keeps the job paused with the typed words saved, and says so plainly, with
Get the new page reader (a Store update of Trivet), Show me the box (point at it once; kept in trivet.json `readers`),
Copy the message and Try again. Settings › Trivet › Check all three now looks for each box.

## Saving code (the safe part of the mockups' "as Dragongamer9")

With a git checkout chosen (Team room or Settings › Trivet), each job gets its own branch `trivet/job-N-<words>` in a
`git worktree` under `~/.local/share/hearth-trivet/work` (the owner's own checkout is never touched). Files from
answers (only paths inside the checkout, never `.git`) are written and committed by git with the name and email set
in that checkout, with no lines added. The branch is sent to the checkout's remote with the checkout's own sign-in
(credential helper or ssh key; `GIT_TERMINAL_PROMPT=0`, ssh BatchMode: git never stops to ask, and Trivet never sees a
token). CI's result and picture come from GitHub's `gh` command when it's installed and signed in (its own sign-in).
Approve merges the job's branch into the branch it came from and sends that; it never merges into main or master
and releases nothing. The job page's House rules check is what Trivet can check on the branch itself.

## Files

- `~/.config/nimbus/trivet.json`: settings (red flag 9: written only when changed, merged, atomic, .bak; both Settings
  apps write the same keys through hearth_settings_io).
- `~/.local/share/hearth-trivet/jobs.json`: the jobs; `profiles/`: the three sites' web profiles; `work/`: the jobs'
  branches; `trivet.log`: what Trivet did.
- `~/.local/state/hearth-trivet/sites.json`: what Trivet last saw of the sites, with its time (what the Settings
  apps show: red flag 18).

## Settings

Settings › Hearth › Trivet in both Settings apps (`cats/trivet.rs`, `SetTrivet.qml`) and Trivet's own Settings tab:
which AI is in which spot, Hand off by itself, Ask me before hand-offs to, Most hand-offs per job, When I type in a
chat, the pause before a hand-off, Layout, Spot sizes (Make them even), Popped-out spots, Each job gets a new chat,
Clear sign-ins and chats, the house rules (prefilled from hearth-os CLAUDE.md; Read CLAUDE.md again), When a site
changes, and where jobs' code is saved. The Settings apps ask Trivet itself for what only its window can do:
`hearth-trivet --check`, `--signin`, `--show-box <ai>`, `--read-rules`, `--clear`.

## Controller, mouse, keyboard, touch

LB/RB next spot, A select (into a chat), Y type to the team, X team room, ☰ Settings (Pause all with the team room
open), B back; the D-pad and left stick move the focus. While a chat has the focus, Trivet's script there passes
Trivet's own buttons on. The hint bar shows in Game Mode and whenever the controller is used.

## Tests

`trivet.yml` (Debian trixie): `cargo test` (settings, page readers, the hand-off words and answers, jobs, the git
branch, the house rules), then the window on a headless Wayland screen against stand-ins for the three chats
(`tests/fixtures/sites`): a whole job from the owner's words to JOB DONE through all three, its commits as the
checkout's name with no added lines, sent to the checkout's remote; every board pictured at 100 %, 150 % and 1280 x 800.
