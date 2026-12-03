# Server mode (Hearth 1.6)

Server mode is a third mode next to **Steam Game Mode** and **Desktop Mode** (Mantel), for a PC that's also your home
server. It's the same Hearth OS image with a switch (Settings › Home server › Server mode › **Use Server mode**), no
separate edition, and it's **off until you turn it on**: Hearth still starts in Game Mode unless you pick Server mode.

The dashboard has the **gold look of the Hearth AI Command Center** (since the update after 1.10): the AIs on this PC are
drawn as living **cores**, exactly as the Command Center's Live view draws them (AI chat as a wire globe named after its
loaded model, ComfyUI a pixel grid, Voices a sound wave, Whisper ripples, AI sharing a nebula), and the one that's working
moves in its own way and sends out rings. The status card adds **last-hour graphs** (graphics memory, storage, power,
network: kept only on the screen), and the right column shows **Next** (the schedule's next switch), **graphics memory by
app**, the running services, alerts and **your phone** (the web page's address with a QR code, made once by qrencode in
the runtime folder). Reduce motion keeps the cores still.

In Server mode the screen shows one full-screen **dashboard**: is everything fine, the **Play** button (Game Mode), every
service as a tile (AI chat, Pictures, Media, Storage, Backups, Heat & power, Who's connected, Remote desktop) and the
latest alerts. Nothing else runs on the screen: no Steam, no desktop, no taskbar or menu. Your services (shared folders,
Jellyfin, Ollama, ComfyUI, Kokoro, Sunshine, backups, AI sharing) keep running as their own services underneath; the
dashboard only shows them and lets you restart or pause them.

## Using it

| On the dashboard | Controller | Keyboard |
|---|---|---|
| Open a tile (its details) / the Play button | A | Enter |
| Restart the selected service | X | X or the Menu key |
| Pause or resume the selected service | Y | Y |
| Menu: Game Mode, Desktop Mode, Server mode settings, Hearth Settings, Screen off, Sleep, Restart, Turn off | ☰ | M |
| Play: switch to Game Mode | Guide | G |
| Back / cancel | B | Esc |

- **Play** (or Guide) shows a **5-second countdown**: what pauses while you play (Pictures stop with their queue kept, AI
  chat switches to the small model, voices pause, backups wait) and what keeps working (shared folders, media, Tailscale,
  the web page, remote desktop). **A** switches now, **B** cancels. It then switches to Steam Game Mode the way Game Mode
  and Desktop Mode already switch (nimbus-mode), without signing out.
- **Leaving Game Mode** (Steam's "Switch to Desktop") comes back to Server mode, and **Back in Server mode** says how long
  you played and what's coming back. Desktop Mode is in the dashboard's menu.
- **Idle**: after the minutes you chose with nothing pressed, the screen **dims** to a clock and the status (dark grey,
  kind to OLED screens), then goes **black** (and off, when `wlopm` is installed). Any button wakes it.
- The PC **stays awake** in Server mode (unless you chose a Sleep time). With **Lower power limits when idle** on, after a
  while with no jobs the processor goes to power-saver and an Nvidia graphics card to the limit you chose (120 W by
  default); full power comes back the moment a job starts, always before Game Mode, and whenever Server mode ends.

## Home server pages (from ZimaOS, approved Dec 3, 2026)

Mockups `docs/mockups/home-server`, checklist `docs/mockups/checklists/home-server.md`. Five tiles come first on the
dashboard (they take the place of the older Server apps and Drive health tiles), and each opens full screen in the
boards' look (`Home*.qml`, data from `hearth-server-home view <page>` every 5 s while it shows; the dashboard reads the
tiles from its last answer and asks for a new one in the background, so it never waits):

- **Server apps**: one press (Get) downloads an app and turns it on (`hearth-server-apps get`). Kinds (LB RB), Search
  (Y), each app's "Hearth will" (its folder, Tailscale only or home and Tailscale, its account, its settings backed up
  every night), Open (its address as a code for your phone). New in the catalog: Nextcloud, Home Assistant, Paperless
  (with its own cache in one pod, its password made once and kept with the others), qBittorrent, Uptime Kuma. **The
  Hearth Store publishes more** in its signed list (catalog.json's `serverApps`): used only when the owner's key signed
  it and it's newer than the built-in list; a listed app may only use images from docker.io or ghcr.io, ports from 1024
  up and folders of its own, and a built-in app only gets new words from it. Every night (the world backups' timer, now
  on whenever an app is installed) each app's settings folders go to `Settings backups` beside its data (7 kept), and
  the registry is asked (by digest, nothing downloaded) whether a newer version is out: its card then says Update.
- **Drives**: the pool (a Hearth btrfs drive, read from `/sys/fs/btrfs` without root), what uses it, each drive's
  health and temperature from the root helper's record, the warning for a drive wearing out (worn spots it moved this
  month, counted from the month's first look), and **Add a drive** for an empty drive: More space (`grow`: it joins the
  pool as it is, nothing moves), Safe copy (mirror), Fast drive for apps (new server apps keep their data there; apps
  already set up keep theirs where they are) or Its own drive. Set it up asks twice, the second time naming the drive;
  the root helper still refuses the system drive and any drive in use.
- **Photo backup**: Immich's own database (inside its pod, nothing changed) for each phone's backups today and when it
  last backed up; Add phone shows Immich's address as a code for the Immich app; today's pictures are Immich's own
  previews; Keep safe's "a second copy on Hearth Storage" is Server mode's own choice (`server-home.json`).
- **Sharing**: the home server's shared folders (on or off), its links (with "can upload too": the link's page takes
  files into its own folder) and the drop zone; **links for anyone, anywhere** with `hearth-home-server public-links on`
  (Tailscale Funnel to a links-only door on 127.0.0.1:8098: Files on the web, the drop-off and your server apps are never
  on it); the **locked folder** is a locked Briefcase (`~/Private`, gocryptfs: locks after 15 minutes and on sleep).
- **Away from home**: your Tailscale devices (connected or last seen, how quick each answers: one `tailscale ping` a
  minute in the background), Add a device (a code for the phone's camera) and **what each app is using**, read from
  the kernel (each app's control group and network counters; Jellyfin counts its own bytes with `IPAccounting=yes`):
  tap one to restart it, pause it, or give it more or less memory (`hearth-server-apps app|memory`).

How it ships (red flag 14): the pages are in Mantel's shell folder, so they come as a **Mantel** Store update; the
session (a **Session** Store update) starts the Store's Mantel copy of `server-mode.qml` when hearth-part allows it,
and starts again at once with the built-in one if it never says it's up; the drive choices are in the **Home server
helper** Store part.

## Settings

- **Settings › Home server › Server mode**: Use Server mode, Open now, Startup and schedule; power when idle (limits, drive
  spin-down, the screen dimming then off, sleep); **what pauses when you play** (Light mode's own settings, the same ones as
  Home server › Gaming: one source of truth); the **web page** (on/off, its PIN, and what it may do).
- **Settings › System › Startup** (and Gaming › Start in): start in Game Mode, Desktop Mode or Server mode. With Server mode
  on you can **follow a schedule** instead (weekdays and the weekend, each a few changes such as "Server mode from 12 AM,
  Game Mode from 6 PM"). **There is no schedule unless you make one.** A change never closes a game (it waits until the
  game ends), never switches away from Desktop Mode, and counts down 10 seconds on the dashboard first.
- **AI chat while you play**: "Switch to the small model" (the default once Server mode is on): the big model
  (qwen3:30b-a3b) leaves the graphics card and **qwen3:14b runs on the processor** (Ollama `num_gpu 0`, kept loaded), so
  your other devices still get answers; back in Server mode the small one is unloaded and the big one loads again on the
  next question. Only when qwen3:14b is downloaded; models are never downloaded or deleted by this. The other choices:
  unload the model, stop AI chat, keep it loaded.
- **Pictures (ComfyUI) while you play**: "Stop, keep the queue": ComfyUI finishes the picture it's making (up to 2½
  minutes), its queue is saved (root only, `/run/hearth/comfyui-queue.json`, 0600), and put back in order when it
  starts again.

Server mode's own choices are in `~/.config/nimbus/server-mode.json` (written through hearth_settings_io: only the key you
change, atomic, `.bak`, merged under the lock; defaults are filled in when read and never saved). Start in is
`session.conf`'s `NIMBUS_START_MODE` (only that line changes). State is never in settings: the PIN's hash and the web
page's sign-ins (`~/.local/state/nimbus/server-mode-web.json`, 0600) and `$XDG_RUNTIME_DIR/hearth-server/` (requests, the
countdown, what idle power changed, pauses you made).

## The web page (port 8460)

`http://<your PC's name>:8460` on your phone or laptop (phone and laptop layouts): status, every service with Pause and
Restart, switch modes, sleep or restart the PC.

- **Only over Tailscale, never the internet or your home network**: it listens only on `127.0.0.1` and this PC's
  Tailscale address, refuses any other address (only 127.0.0.0/8, ::1, 100.64.0.0/10 and fd7a:115c:a1e0::/48 get an
  answer), and the home server's nftables rule (table `inet hearth_home_server`) drops port 8460 on every interface but
  `lo` and `tailscale0` while the page is on.
- **PIN protected**: 4 to 12 digits, set in Settings with a PIN pad (D-pad and A, typed digits, or the mouse: Server mode's
  Settings has no on-screen keyboard); only a PBKDF2-SHA256 hash is kept. Spaces around it and a phone's full-width digits
  are fine; anything else gets a message saying what to type. A typo that isn't a PIN at all isn't counted as a wrong one. A device that typed it stays signed
  in for 30 days (an HttpOnly, SameSite=Strict cookie; only its hash is kept on the PC). Five wrong PINs in five minutes:
  wait. A new PIN signs every device out. No PIN, nobody gets in.
- **It can do everything, and each permission can be turned off** in Settings: restart and pause services, switch modes,
  sleep or restart the PC, and "show it on my other Hearth devices" (the read-only summary below, without the PIN).
- Writes need the page's own header (`X-Hearth: 1`) and its own origin (the browser's `Sec-Fetch-Site: same-origin`, or
  an `Origin` that is this page or `null`), so another site can't press its buttons. The page is served with
  `Referrer-Policy: same-origin`: 1.6 and 1.7 sent `no-referrer`, which makes browsers send `Origin: null` with every
  POST, so the PIN was always refused ("Not from this page"). The page
  never runs anything itself: it leaves a request for the session's **agent** (`hearth-server-mode agent`, running in your
  sign-in at the PC), which checks it again. A switch or sleep from the web shows a **10-second countdown on the home
  screen** (cancel it there with B); nothing switches while a game is running, and the web can't switch away from Desktop
  Mode (someone may be working there).
- Its user service, `hearth-server-mode-web.service`, is off in the image and enabled for your account only when you turn
  the page on and have set a PIN.

`GET /api/summary` is the dashboard in short (read only; JSON): Hearth Link and Quick Access on your Ally can read it from
your Tailscale devices without the PIN while "show it on my other Hearth devices" is on. On the PC itself:
`hearth-server-mode summary`.

## How the session works (and why it always ends in Game Mode)

`nimbus-session` has a `server` mode (`run_server`, between its `# >>> server mode` marks). It starts **labwc with its own
folder** (`desktop/server/labwc`: no shortcuts, no root menu) whose autostart runs only the dashboard
(`quickshell -p desktop/shell/server-mode.qml`). Every failure path ends in Game Mode:

- Server mode off, labwc / Quickshell / its files missing, an extra multi-seat player: Game Mode (the reason in
  `$XDG_RUNTIME_DIR/hearth-server-mode-failed`).
- The dashboard must say it's up (`$XDG_RUNTIME_DIR/hearth-server-dash-up`) within 60 seconds, or labwc is closed and Game
  Mode opens: a black screen never stays.
- The dashboard closing three times within 20 seconds of starting: the autostart gives up and ends labwc; Game Mode opens.
- labwc ending without a switch asked for: Game Mode.
- Two failed runs within 10 minutes: Server mode is paused (Game Mode at every start) until you open it yourself (Settings'
  Open now, `nimbus-mode server`) or a run stays up for 2 minutes.
- Server mode failing never comes back to Server mode by itself, so it never goes back and forth; Steam Game Mode failing
  after you pressed Play comes back to Server mode (it's working), as Steam Game Mode's own fallback normally goes to
  Desktop Mode.

With Server mode off, nothing in Game Mode or Desktop Mode changes: the session never even asks the helper (it's only asked
when Start in is Server mode or Server mode's settings file exists). `hearth.mode=desktop` on the kernel line, B or Guide
held at start, and Hearth Recovery's "Desktop Mode this time" all still win. Settings' Open now and `nimbus-mode server`
switch from Game Mode or Desktop Mode the usual way.

## Hearth Link and the Ally

The summary at `/api/summary` (and `hearth-server-mode summary`) is what a Hearth Link page or Quick Access panel shows (the
mockup's "ally" screen). Until that page exists, the Ally can open the web page in a browser. (Follow-up: a Server mode
page in Hearth Link's Decky plugin reading `/api/summary`, and the Hearth AI Command Center honouring the small model while
playing, e.g. from AI sharing's document.)

## Files

- `hosts/linux/session/nimbus-session` (`run_server`, `server_start_mode`, `server_return`), `nimbus-mode server`
- `hosts/linux/desktop/server/labwc/` (rc.xml, environment, autostart)
- `hosts/linux/desktop/shell/server-mode.qml`, `ServerDash.qml`, `ServerTile.qml`, `ServerDetail.qml`, `ServerBack.qml`,
  `ServerLine.qml`, `ServerButton.qml`; Settings: `SetServerMode.qml`, `SetPinPad.qml`, `SetStartup.qml`, `StartInChoice.qml`
- `hosts/linux/desktop/shell/hearth-server-mode` (the helper, the agent, the web server) and `server-mode-web.html`
- `os/system_files/usr/lib/systemd/user/hearth-server-mode-web.service`
- the root helper `hearth-home-server-helper`: `svc`, `gpu-limit`, the small model and ComfyUI's queue in `services run`,
  port 8460 in the Tailscale-only rule
- Tests: `hosts/linux/test/test_hearth_server_mode.py` (Home server workflow); screenshots in desktop-test.yml
  (`shots/server-mode/`)

## Ithil (1.13)

When Hearth AI (Ithil, the owner's own AI app) is installed on the server, she keeps living in Server mode: her app starts
with the dashboard, and an **Ithil** tile (two tiles wide, after the AI team) shows whether she's awake, her mood, what
she's focused on, her four needs and a small live 3D brain lit by her real event log. A opens her: the big live 3D / 4D
brain (Live, Last 24 hours, Her whole life; LB / RB or the arrows move through time, View is X-ray), Right now, Today, her
brain on this PC and where she can be reached from. A talks to her (her app's window; Guide brings the dashboard back),
X restarts her app, Y puts her to sleep (press twice), ☰ opens her settings. Hearth only reads her files
(`hearth_ithil.py`; her log is opened read-only) and never shows her key. Mockups: `next-update/server-ithil-*.png`.


## Game download cache and ad blocker (1.13)

Two tiles, both off until you turn them on (A on the tile, then A on the page). They share one DNS server on this PC
(AdGuard Home in a system container, `hearth-server-dns`, `/etc/hearth/server-dns.json`); neither is ever part of
starting the PC: their units have no `[Install]`, and `hearth-server-dns.timer` (enabled only while one is on) starts
them a minute after the PC starts.

- **Game download cache**: LANCache (`lancachenet/monolithic`, port 80 on this PC's home-network and Tailscale
  addresses) keeps each Steam, Epic Games, Battle.net and Xbox / Microsoft Store download (each store has its own
  switch), so every other device at home gets it from here. The DNS sends only those stores' download names here; the
  cache itself looks names up on the internet. Its page: saved this week (from LANCache's own log: what came from the
  cache was saved, what came from the internet came once), the days, who's downloading right now, the stores, the
  space (the oldest games leave first when it's full) and X Empty the cache (asks twice).
- **Ad blocker**: AdGuard Home with AdGuard's DNS filter. Your devices: this PC and your Tailscale devices, each with
  its switch and "Pause for 1 hour" (Y), plus everything else on your Wi-Fi when your router hands this PC out as its
  DNS server. X allows a site that breaks. Y on the ad blocker itself pauses blocking for an hour.
- **Every Hearth device** runs `hearth-dns-client`: it finds the server (the one Tailscale device that answers
  `hearth-dns.hearth`) and has the network card ask it (NetworkManager's runtime setting, never saved) only while it
  answers; two missed answers in a row (10 seconds) and the card's own settings come back. Nothing waits for the
  server, and a restart clears everything. Devices ask over Tailscale, so the server knows each one by name.

## Quiet hours and rules (1.13)

`hearth-server-rules` (`/etc/hearth/server-rules.json`; its timer runs every minute only while one of your quiet times
or rules is on). Quiet hours: at your times and days, fans capped (only fans this PC lets software drive, and never
while anything is at 75 °C or more: checked every 3 seconds, given back to the firmware at once), the graphics card's
power capped, AI pictures and dubs wait, downloads from the internet at half the fastest speed this PC has seen
lately. Rules: When someone is watching Jellyfin, a game runs, a device is connected, a time, a drive is too hot or
power use is high → AI pictures wait, voices wait, downloads slower, backups wait, fans capped, tell my phone. Each is
off until you make it and can be paused (Y, an hour). A game running on this PC lifts all of it; things you start
yourself (Back up now) run anyway. What waits is written to `/run/hearth/server-rules/now.json`, which the home
server's services (Light mode's own code: ComfyUI's queue kept and put back), Voice Studio's queue and Phone
notifications read.

## Colibri, a second AI engine (1.14)

[Colibri](https://github.com/JustVugg/colibri) runs **much bigger AI models than fit on the graphics card**: the parts a
model uses most sit on the graphics card, the next ones in memory, and the rest are read from your fast (NVMe) drive as
they're needed. Bigger models are smarter but slower: a model that fits in memory answers about as fast as Ollama, one
that streams from the drive may take a second or more per word. It's **off until you choose it**, and it never changes
anything about Ollama, Server mode or Game Mode unless you pick it.

**Settings › Home server › Server mode › AI engine** (`SetAIEngine.qml`, helper `hearth-colibri`):

- **Server mode runs**: Ollama (as before), Colibri, or both side by side. Choosing Colibri only turns Ollama off; Hearth
  turns the new one on first, so there's never a moment with neither.
- **Install Colibri**: about 14 MB, Colibri's own release (pinned: v2.1.0), checked against the SHA-256 Hearth pins
  *and* the one on Colibri's release page before anything is unpacked, into `~/.local/share/hearth/colibri/engine`.
  Nothing of Colibri is in the Hearth image, and nothing is downloaded while the image is built.
- **Models**, in two groups, every one listed with its download size, the disk it needs (the download plus 5%, at
  least 5 GB) and an honest fit for *this* PC (read from the PC: its memory, its graphics card and the free space where
  your models go):
  - **Runs well** (roughly 10–30 words a second: it all fits in memory), **Slow** (a few a second), **Very slow — streams
    from disk** (about one a second or less), **Won't run here** (not enough memory), **Not enough disk space**. Beside
    it, what Colibri itself measured on other PCs, so nothing is promised. After the first answer the dashboard shows
    this PC's real speed.
  - **Standard (filtered)**: Colibri's own catalog, read live from Colibri (`coli setup --list --all --json`), so new
    models appear when Colibri adds them. On the owner's PC (32 GB, RTX 5070 12 GB): Qwen3.6 35B and Qwen3 Coder 30B
    run well; DeepSeek V4 Flash, Qwen3.8, MiMo Flash, GLM-5.2/5.3 and Kimi K3 (1.56 TB) are very slow from the drive;
    MiMo Pro and Inkling need more memory than it has. The recommended one is marked.
  - **Uncensored**: "abliterated" builds (refusals taken out) on Hugging Face of models Colibri runs, each in every
    size its repository has, from the smallest to the largest. Only builds checked on Hugging Face are listed (repo,
    every file and its exact size; Nov 16, 2026), the same list Hearth AI uses:

    | Model | Repository | Colibri reads it as | Sizes | Licence |
    |---|---|---|---|---|
    | Huihui Qwen3.6-35B-A3B abliterated | `huihui-ai/Huihui-Qwen3.6-35B-A3B-abliterated-MTP-GGUF` | qwen35moe | Q2_K 13.2 … **Q4_K 21.7** … F16 71.1 GB (7) | Apache-2.0 |
    | Qwen3-30B-A3B abliterated (mlabonne) | `mradermacher/Qwen3-30B-A3B-abliterated-GGUF` | qwen3moe | Q2_K 11.3 … Q8_0 32.5 GB (11) | Apache-2.0 |
    | Huihui Qwen3-8B abliterated v2 | `mradermacher/Huihui-Qwen3-8B-abliterated-v2-GGUF` | qwen3 | Q2_K 3.3 … F16 16.4 GB (12) | Apache-2.0 |
    | Huihui Qwen3.8-Flash-Next abliterated | `huihui-ai/Huihui-Qwen3.8-Flash-Next-abliterated-GGUF` | qwen4exp | Swift IQ2_XS 68.2, UD-IQ4_XS 93.7 … BF16 354 GB, split files (7) | Qwen community licence 1.0 |
    | Huihui Qwen3.6-35B-A3B abliterated (more sizes) | `mradermacher/Huihui-Qwen3.6-35B-A3B-abliterated-GGUF` | qwen35moe | Q2_K 12.9 … Q8_0 36.9 GB (11) | Apache-2.0 |
    | Huihui Qwen3.5-35B-A3B abliterated | `mradermacher/Huihui-Qwen3.5-35B-A3B-abliterated-GGUF` | qwen35moe | Q2_K 12.8 … Q8_0 36.9 GB (11) | Apache-2.0 |
    | Huihui Qwen3-30B-A3B Instruct 2507 abliterated | `mradermacher/Huihui-Qwen3-30B-A3B-Instruct-2507-abliterated-GGUF` | qwen3moe | Q2_K 11.3 … Q8_0 32.5 GB (11) | Apache-2.0 |
    | Huihui Qwen3-Coder-30B-A3B abliterated | `mradermacher/Huihui-Qwen3-Coder-30B-A3B-Instruct-abliterated-GGUF` | qwen3moe | Q2_K 11.3 … Q8_0 32.5 GB (11) | Apache-2.0 |

    Marked for the owner's PC (32 GB): Huihui Qwen3.6-35B-A3B abliterated, Q4_K. The memory figures for these builds are
    estimates from the file size (Colibri's planner decides on the real files). They answer anything: keep them off a
    PC children use. The list is a data file (`/usr/share/hearth/ai-models.json`, below), updated without touching code.
- **Downloads** start only when you press a model **twice**, one at a time, and only after a free-space check. A catalog
  model is downloaded by Colibri's own setup (resumable, every file checked). An uncensored build is downloaded over
  https from Hugging Face (resumable), its size and SHA-256 checked against what Hugging Face lists for it (a wrong one is
  deleted), then made ready by `coli import` (split models: every part, then the first one imported). Progress shows on the page; Cancel keeps what's there.
- **Models folder**: your Home (`~/colibri-models`) or any drive you can write to.
- **Hearth's own AI uses**: Ollama (the default) or Colibri, for Hearth's AI pieces. It changes only when you change it.
- **Stop Colibri while you play** (on): it holds the graphics card's memory, so it stops when Game Mode or a game starts
  and starts again after (Light mode, like AI pictures).

**The service**: `hearth-colibri.service` is your own user service (no install section; `ConditionPathExists` on the
engine, so with no Colibri it doesn't start; with no model picked it ends at once; 5 failed starts in 10 minutes and it's
left stopped). Its timer (`hearth-colibri.timer`, a minute after you sign in) is enabled only while Colibri is on; both
are off in the image. It runs `coli serve` for the model you picked on **127.0.0.1:11440** (Colibri's own 8000 is left
alone, and 11434 stays Ollama's), and while Tailscale is up it also answers on this PC's Tailscale address, only to
Tailscale addresses, with that port in Hearth's Tailscale-only firewall rule while it's on, the same as Ollama. If it
fails, nothing else is touched.

**The dashboard**: a **Big AI** tile after AI chat while Colibri is on: its model, tokens per second on the last answer,
its address, what happens while you play; X restarts it, Y pauses it. Send logs' "Server mode and its services" has its
state, journal (this start and the one before), its downloads and installs, and `hearth-colibri status`.

**For other apps** (Hearth AI / Ithil, the Command Center): Colibri speaks the OpenAI API at
`http://127.0.0.1:11440/v1` (`/v1/chat/completions`, `/v1/models`) and Anthropic's at `http://127.0.0.1:11440`
(`/v1/messages`); the `model` is the id you picked (for example `qwen36-35b`, as `/v1/models` says). No key is needed on
this PC. Two files tell them more:

- `~/.config/nimbus/ai-engines.json` (`hearth_ai_engines.py`, through hearth_settings_io: only what you change, `.bak`,
  merged under the lock): `default` (`ollama` unless you change it), `colibri.model`, `colibri.modelsDir`, and `engines`,
  the addresses that follow from them (`[{"id": "ollama", "baseUrl": "http://127.0.0.1:11434/v1"}, {"id": "colibri",
  "baseUrl": "http://127.0.0.1:11440/v1", "model": "…", "cli": "…/engine/coli", "setupHome": "…", "modelsDir": "…",
  "use": [...]}]`), written again with each change you make, never by itself. No file: Ollama, as before 1.14.
- `/usr/share/hearth/ai-models.json`: every model Hearth offers, in Hearth AI's shape (its docs/colibri.md
  "Uncensored models"): `{"updated", "recommend": [{"min_ram_gb", "model", "quant"}], "models": [{"id", "group":
  "uncensored", "name", "repo", "arch", "engine", "license", "base", "method", "size", "summary", "quants": [{"quant",
  "files", "bytes", "download_gb", "ram_min_gb", "ram_good_gb"}]}], "standard": {"models": [Colibri's catalog]}}`. It's
  in the image and updated with Hearth; `standard` is a copy of Colibri's v2.1.0 catalog (Hearth reads Colibri's live).
- An app that downloads a model itself (Ithil's "Install & use" runs `coli setup --model ID --no-start`, or downloads
  a GGUF and runs `coli import --out FOLDER`) then runs `hearth-colibri use ID` (or `hearth-colibri use ID FOLDER` for
  an imported one): Hearth finds the model (its setup folder, Colibri's own, a models folder with Colibri's complete
  download record, or FOLDER), picks it, serves it, and restarts Colibri if it's running.

**Licences**: Colibri is Apache-2.0 (Copyright 2026 Vincenzo Fornaro), downloaded from its release by you, never
bundled. Each model keeps its authors' licence (shown beside it; Qwen-Image-2.1 is non-commercial only). The uncensored
builds are Apache-2.0.

**Files**: `hosts/linux/desktop/shell/hearth-colibri`, `hearth_ai_engines.py`, `SetAIEngine.qml`;
`os/system_files/usr/lib/systemd/user/hearth-colibri.{service,timer}`; `os/system_files/usr/share/hearth/ai-models.json`;
the Light mode and firewall parts in `hearth-home-server` (`colibriOn`, `colibriPause`) and `hearth-home-server-helper`
(`USER_APPS`); the tile in `hearth-server-mode`; Send logs in `hosts/hearth-core/src/logs.rs`. Tests:
`hosts/linux/test/test_hearth_colibri.py` (a stand-in `coli` and OpenAI server); screenshots: `.github/workflows/colibri.yml`.

## On the Fedora edition (1.16)

The Fedora edition has no labwc and no Quickshell (before 1.16 Server mode fell back to Game Mode at every start there).
Its dashboard is **hearth-server-app** (`hosts/hearth-ui/apps/server`, pure Rust): server-mode.qml and ServerDash.qml
ported, with the same helper (`hearth-server-mode dash`, `go`, `service`, `power`, `idle-power`, `cancel`, `ithil-*`),
the same files and marks (`hearth-server-dash-up`, `hearth-server-dash-alive`, `hearth-server/countdown.json`), the
controller through hearth-pad and Settings through hearth-settings (it opens above the dashboard). It runs full screen
in **cage**, a kiosk compositor (one app on the screen, it ends when that app's watcher ends): chosen over a KWin kiosk
setup because it is exactly labwc's role here (the session waits for the dashboard, ends the compositor to switch, and
cage ends by itself when the watcher gives up), small, and draws through Nvidia's GBM / EGL like labwc (software cursor
on Nvidia, `WLR_NO_HARDWARE_CURSORS=1`). `desktop/server/cage/run` watches the dashboard as labwc's autostart does
(three quick closes: it gives up; no alive mark for 45 s: restarted; after two quick closes it draws with the processor).
nimbus-session (`server_display`) uses labwc whenever labwc and Quickshell are there, else cage when cage and
hearth-server-app are; every fallback is the same, and while Game Mode is off on this PC a failed Server mode opens
Desktop Mode instead. The home server's services are system and user units and keep running whatever the screen shows.
Its own pages for the AI team (the live mesh), Ithil (her 3D / 4D brain, ported from ithil-brain.js), the game download
cache, the ad blocker and quiet hours & rules are Mantel's. The AIs' cores move as on Mantel (ServerCore.qml's motions
at the screen's rate, the "ready" breathing and the dim screen's faint cores too; the owner, Nov 20: "smooth like
Mantel"), but never while the screen is off, another window is in front or Reduce motion is on. Only when the app has
to draw with the processor (no graphics card, or the watcher's fallback after two quick closes) do they move in the
light way: 5 times a second, and only while something is at work. The "ready" breathing alone never runs faster than 30 times a
second. **The never-lag guard**: while the cores move, the dashboard measures its own CPU time over about 10 seconds;
over 3 % of one core it goes to 30 a second, still over it goes to the light way, and over the light way's 8 % the
AIs stand still. Each step lasts the rest of that session (nothing is saved, no setting changes), and the dashboard
says "Smooth motion turned down to keep this PC fast" with **Try smooth again**. Guide or ☰ while Settings or Ithil's app is in front
brings the dashboard back: it opens its window again (exit 42, restarted at once by the watcher), and cage shows it on top.
