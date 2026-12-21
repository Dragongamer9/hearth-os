# Hearth Helper

Ask why something isn't working; the helper looks, fixes it, tries it again, and writes a fix note so the fix can go
out to everyone as a Store update. The owner, Dec 7, 2026: "say im trying to play a game and its not working. i can
ask you to see why its not working and you can edit run ect to get it working and then make a note so an update for
whatever is wrong can be pushed"; "Should let the user Pick, like a Sign in for claude gpt ect"; for Claude "if the
claude app is installed on the PC it should be ale to just work"; "it needs to be able to conrtoll the entrie system";
"When the Helper gets done im going to put it to work". Approved boards: `docs/mockups/hearth-helper/`, every part in
`docs/mockups/checklists/hearth-helper.md`. "Hearth Helper" is a working name.

How it ships (red flags 13, 14, 15, 24): a Hearth Store app people Get (`hearth-helper-app`, in quick-update.yml main
and test; never built in), with its own section in both Settings apps. Anything it needs from the system it asks for
through hearth-admin with the admin password, once per job.

## The parts

1. **The tools** (`hosts/hearth-ui/apps/helper/src/tools/`): everything the helper can look at or change is one named
   tool with plain-word text for what it does: read a game's log, its launch settings and Proton version (Steam through
   Proton Manager's `steam.rs`, Lutris through Game Fixer's `lutris.rs`: shared, not copied), the graphics driver,
   free space, sound output, a setting's value; change a launch option, switch Proton, clear a shader cache, set a
   setting, run a command, start a game and watch it. Reading tools never change anything.
   Built so far: pc_facts, graphics, free_space, steam_games, hearth_log (looking); steam_set_proton,
   steam_set_launch_options (changing, undoable) and run_command (`tools/command.rs`: any shell command as the
   person, written down as run, not undoable).
   After the first try on the owner's PC (Dec 8): `open_app` and the session's display variables for what the
   helper starts (`tools/session.rs`), `list_dir`, `read_file`, `write_file` with exact Undo (`tools/files.rs`;
   never where passwords, keys or sign-ins are kept), and background jobs for run_command (`job_status`,
   `job_stop`). Then the screen tools (`tools/screen.rs`), `admin_command` (pkexec: Mantel's own password window
   asks; the helper and the AI never see the password), `power` (restart, shut down, sign out, sleep, five seconds
   after answering) and the one guard the owner kept (`command::guard`): what touches how the PC starts, a disk's
   partitions, or would delete the whole home folder or the system opens Hearth's own yes/no on the PC
   (`hearth-helper ask`, `tools/ask.rs`, the bin's `ask.rs`); only its Yes button runs it, no desktop to ask on is
   a No, and while it or the password window is up the click, typing, key and window tools refuse.
   The owner, Dec 9: "Should ask me inside Claude not on the PC" (he may be on his phone). So by default that yes
   is asked in the AI's own chat: the tool runs nothing, tells the AI to show the person the exact command, and
   hands out a six-digit code good for that one command, once, for 10 minutes; the command runs when the tool is
   called again with it (`ask::ask_in_chat`, `code_ok`). The PC's window is kept for `"ask": "pc"` in helper.json.
   Admin commands ask at the PC (Hearth's password window) unless that PC's owner turned on "Admin work without
   asking on this PC" (the owner, Dec 9: "Everything it ask for permission for needs to be in the Claude app, my PCs
   don't use passwords"): `hearth-helper admin-without-asking on`, or the switch in its window, asks at the PC once
   and installs two root-owned files (`/usr/local/libexec/hearth-helper-root`, which runs one command, and
   `/etc/polkit-1/rules.d/48-hearth-helper-admin.rules`, which lets an administrator signed in at that PC use that
   one program unasked). Off on every PC until turned on: with it on, anything running as that person can run
   commands as admin through that program, and the switch says so.
   Screen tools (`tools/screen.rs`, Desktop Mode): `screenshot` (grim; shown no bigger than 1568 px on its long
   side, and sent to the AI as a picture), `list_windows` and `window_do` (Mantel's own window list), `click` and
   `scroll` (a virtual pointer through /dev/uinput; x and y are places in the last screenshot), `type_text` and
   `press_keys` (wtype). Game Mode isn't built; each tool says so there.
2. **The journal** (`journal.rs`): every change is written down before it's made (what, when, what was asked, which
   AI, the old value) so it can be undone exactly; "What the helper changed" in Settings reads it. Kept with the
   settings helpers (atomic, .bak, never overwritten when unreadable: red flag 9). A change with nothing to undo says so.
3. **Asking first** (`ask.rs`): by default every change is shown and waits (Do it / Just this step / Not now). Admin
   changes go through hearth-admin, the person types the password, the helper never sees it. Anything touching how the
   PC starts is always shown first, whatever the setting (red flag 2).
4. **The AIs** (`brains/`): one small interface (send the conversation and the tool list, get text or a tool call).
   - **Claude through the Claude app**: Hearth runs a local connector (`hearth-helper connector`, MCP over stdio) that
     offers the same tools; Hearth adds it to the Claude app's and Claude Code's settings when they're installed, and
     "Fix it" opens the Claude app with the problem filled in. Anthropic doesn't let other apps offer claude.ai
     sign-in, so this is the way that uses the plan the person already has.
     Built: `hearth-helper setup-claude` (`claude_setup.rs`; `off` takes it out, `status` reads where each app
     stands). It adds one entry, "hearth-helper", to `~/.config/Claude/claude_desktop_config.json` and
     `~/.claude.json`, found through the Hearth Store's starter each time (never a version's folder), and leaves a file it
     can't read exactly as it is.
   - **A key** (Claude, ChatGPT, Gemini): kept only on this PC, readable only by the person, never in a log, a fix
     note or a repo.
   - **Another PC of yours** (Ithil or any model with an OpenAI-style address) over Hearth Link.
   - ChatGPT sign-in is drawn disabled with why until OpenAI accepts Hearth as a participating app.
   - **ChatGPT and Grok Build through their own apps, exactly like Claude** (`ai_setup.rs`; the owner, Dec 9 and
     Dec 18, 2026: "ANYthing that you can do with the helper GPT can do it as well"): `hearth-helper setup-chatgpt |
     setup-grok [off|status]` adds `[mcp_servers.hearth-helper]` to `~/.codex/config.toml` (the ChatGPT app and
     Codex share it) or `~/.grok/config.toml`, with `tool_timeout_sec = 300` (ChatGPT otherwise gives a tool 60
     seconds; the helper's own waits go to 180) and `HEARTH_HELPER_AI`. The file is read by what it means (the
     `toml` crate), not how it's written: the ChatGPT app rewrites it in its own style and it stays connected.
     Status says `connected`, `named` (who the entry says it is) and `fix` (it works, but names another AI or waits
     too little: Connect puts it right). Writing changes only Hearth's two tables, keeps every other byte, refuses a
     file that can't be read or isn't valid TOML or has Hearth's entry inside another table, checks the new file
     means the same apart from Hearth's entry, and saves atomically with a .bak. The connector takes who is asking
     from the app's own name for itself (initialize's clientInfo: claude…, codex/chatgpt, grok) before the setting.
     Every tool, the yes in the chat with its code, screenshots as pictures and What the helper changed work the
     same for each (connector.rs's parity test runs tools/list and calls under each name). The helper's window and
     both Settings apps show Connect ChatGPT and Connect Grok Build beside Connect Claude, each read live.
   - **Let ChatGPT control this PC** (`chatgpt_control.rs`, `hearth-helper chatgpt-control [status|on|off|test]`;
     Settings › Hearth › AI › ChatGPT in both Settings apps, `cats/apps/chatgpt.rs` and `SetChatGPT.qml`; the owner,
     Dec 20, 2026: "get Hearth OS setup to were GPT can Control and do everything you can do as well"). One switch
     gives the ChatGPT app and Codex everything Claude has on this PC:
     1. Hearth Helper's connector (Connect ChatGPT above), so every tool and every yes works the same.
     2. Claude's other connectors on this PC (the o3de-bridge, Hearth Engine's hearth-mcp, anything else in
        `~/.claude.json` or the Claude app's settings), copied as `[mcp_servers.NAME]` programs. One that needs a key or
        a sign-in, or lives on the web, is never copied (Hearth never handles keys): the page says to add it in
        ChatGPT's own settings.
     3. Internet for Codex's own commands (`[sandbox_workspace_write] network_access = true`), so `gh` (logs in
        hearth-logs, the owner's repos, Store sends through quick-update.yml), `git push` and downloads work there the
        way they do in Claude Code. Codex keeps its sandbox (Hearth never writes `danger-full-access`): nothing in it
        can become admin, so admin work goes through `admin_command`, which asks exactly as it does for Claude. Commands
        that must run outside the sandbox go through the helper's `run_command`, with the same guards.
     4. Let the helper change this PC turned on (each change still asks first). Turning the switch off leaves it, since
        Claude uses it too.
     What Hearth added besides the helper's entry is written in `~/.config/nimbus/helper-chatgpt.json`, so Remove takes
     out exactly that and never a table the person wrote or changed since; every save keeps every other byte, is
     checked to mean the same apart from Hearth's part, and is atomic with a .bak (red flag 9). Test starts the
     connector exactly as ChatGPT's settings say, introduces itself the way Codex does, and asks for the tools and
     `pc_facts` (red flag 18).
   - **The rules**: Codex reads `AGENTS.md`, Claude reads `CLAUDE.md`. `AGENTS.md` is made from `CLAUDE.md` by
     `tools/agents-md.py` (a short note for the other AIs, then CLAUDE.md word for word) and `test_agents_md.py` fails
     when they differ; hearth-workspace, hearth-engine and the AI Command Center do the same.

5. **Using the PC** (`screen.rs`): seeing the screen and using the mouse and keyboard for what has no setting. On
   labwc: screen pictures through the portal Mantel already answers, input through a uinput device Hearth makes (the
   module is already loaded for the on-screen keyboard). The orange frame and the panel are a Mantel layer; Esc, B on a
   controller, or moving the mouse stops or pauses it.
6. **Fix notes** (`notes.rs`): what was wrong, what fixed it, the device and Hearth version; no files, keys or names.
   Sent the way Send logs sends (the counter service), into hearth-logs with a "fix" label, and readable in the app
   exactly as sent.
   Built first, ahead of the boards (ticks nothing in the checklist): `hearth-helper` with nothing after it opens a
   small window (`window.rs`): the switch for changes, Connect Claude, What the helper changed with Undo, and what it
   never does by itself. Pictured by `hearth-apps-rust-shots.d/helper.sh`, which also runs its commands on a made-up
   home.
7. **The windows**: the helper's own window (boards 2 to 4), Settings › Hearth Helper in the Rust Settings app and
   Mantel's (boards 1 and 5), "Fix it" on a game or app, and Win + H.

## Order

1. The journal and the tools that read, with tests. 2. The connector, so Claude can look (nothing changes yet).
3. Changing tools behind Ask first, with Undo. 4. The helper's window and Settings pages, with CI pictures beside the
boards. 5. Keys and another PC's AI. 6. Fix notes. 7. Using the PC. Each step is tried on the owner's PCs before the
next is called done.
