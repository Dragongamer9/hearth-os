# Hearth Memory (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-hearth-memory)

Mockups: hearth-memory/01-this-pc.png, hearth-memory/02-handheld.png, hearth-memory/03-your-devices.png, hearth-memory/04-controller.png
Release: next

The owner, Dec 1: unified memory "were the GPU can tap into system ram and cpu can tap into GPU ram", usable and
testable on any of his devices, and a device "stream data to another pcs ram and use it and could stream it back
with WiFi"; then "Looks good, Remember to make sure they have a handheld version as well it can switch to if it
detects a controller" and "thoes mockups look good do it". A new Hearth Store app people Get (never built in, red flag
15), main and test channels from the Store (red flag 13), off until turned on. Red flags 2 and the freeze rule: the
card always gets its memory back first, the processor always keeps 4 GB, running programs' memory never goes over the
network, the graphics limit (a start-up setting) keeps the old one in the boot menu and never restarts by itself.

Ships as the Hearth Memory Store app (hearth-memory-app, main and test channels in quick-update.yml; the owner picks
when to send it, its number by his MAJOR.SMALL.N scheme). Its root half (the card tier, the graphics limit and the boot
menu's "Hearth OS (memory as before)") is a small package the app makes and installs once with the administrator's
password (`hearth-admin deb-install`, kept across updates by hearth-unlock); nothing needs a Hearth OS release. The Quick
settings line ships with the Hearth Sync (Decky) update, the Settings pages with the Settings app and Mantel updates,
"AI models may use both" and "Send heavy work to" for Forge with Hearth Forge's update; board 3's caches and lent memory
with Hearth Link's Store update (hosts/hearth-link/src/memlend.rs, ai.rs); Ithil's line in Hearth's AI engines list
with Mantel's update (hearth_ai_engines.py).

## Every board

- [x] HM mark, Hearth Memory, the page's subtitle, This PC / Your devices / Settings tabs (the page's own picked), – ▢ ✕ (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "letters: \"HM\","
- [x] YOUR DEVICES on the left: each device with its graphics and memory (its own GB or shared GB), this one marked (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "let mut c = Column::new().push(k::cap::<Msg>(&p, \"Your devices\")).push(k::gap(1.0, 8.0));"
- [x] The credit at the bottom right of each board (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "(\"Hearth Memory\", \"the RAM and the graphics card's memory as one pool, each lending the other\")"

## Board 1 (01-this-pc): a PC with its own graphics card

- [x] WHAT THIS PC HAS: the card and the RAM borrowing each other's spare memory, slower than its own, used as overflow (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "c = c.push(cap(&p, \"What this PC has\"));"
- [x] HOW FAST: the card's own memory, the PC's RAM, through the card's slot, the SSD (swap), measured or read live (needs testing on a device) — hosts/hearth-ui/apps/memory/src/look.rs: "what: \"Through the card's slot\".into()"
- [x] "One pool: N GB" with ON; "N GB of RAM and N GB on the card, each lending the other what it isn't using" (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "format!(\"One pool: {}\", gbw(l.ram.total + card_total))"
- [x] THE PC'S RAM: size, in use, a bar of apps and games, file cache, lent to the card, free (with the key), from /proc/meminfo (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::cap::<Msg>(&p, \"The PC's RAM\")"
- [x] The middle: RAM overflow → card (GB: the card tier's swap in /proc/swaps), card overflow → RAM (AMD's GTT), "Moved through the card's slot at up to N GB/s" (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "\"Moved through the card's slot\".to_string()"
- [x] THE CARD'S MEMORY: size, in use, a bar of games, the desktop, lent to the RAM (with the key) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "\"Lent to the RAM\""
- [x] The last 10 minutes: memory moved each way as two lines, with the key (a point every 5 seconds, kept in Hearth Memory's own notes) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::h2::<Msg>(&p, \"The last 10 minutes\")"
- [x] What happened: a game that wanted more than the card has (how much went to RAM, its fps from MangoHud's log, the card given back first); an AI model split across both (Ollama's own /api/ps); what the helper did (needs testing on a device) — hosts/hearth-ui/apps/memory/src/look.rs: "title: format!(\"An AI model split across both: {name}\")"
- [x] BORROWING: RAM may borrow from the card (switch, Up to 2/4/6/8 GB, only memory the card isn't using, faster than the SSD: the card tier through CUDA or OpenCL); Games may borrow RAM (switch, Up to 4/8/12 GB: a Radeon card's limit; on Nvidia greyed, saying its driver decides); AI models may use both (switch: Forge follows it, Ollama and Colibri split by themselves) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::kv(&p, \"Games may borrow RAM\", sw(a, \"gamesBorrow\", false))"
- [x] KEEPING IT SAFE: a game starts and the card gets its memory back first; never more than half the card's spare memory; a graphics driver hiccup sends RAM overflow to the SSD at once and tells you; turns itself off if anything looks wrong, tells you why, one tap back on (needs testing on a device) — hosts/hearth-ui/apps/memory/system/hearth-memory-root: "def check(card, t, watch=None):"
- [x] A HEARTH STORE APP: off until you turn it on; needs no restart on this PC (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "c = c.push(cap(&p, \"A Hearth Store app\"));"

## Board 2 (02-handheld): shared memory (handhelds and built-in graphics)

- [x] WHAT THIS DEVICE HAS: one memory for both, Linux's limit and the BIOS slice that games mistake for the VRAM (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "c = c.push(cap(&p, \"What this device has\"));"
- [x] "N GB, shared by the processor and the graphics" with ON (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "format!(\"{}, shared by the processor and the graphics\", gbw(l.ram.total))"
- [x] RIGHT NOW: the game running, a bar of set aside by the BIOS, graphics, processor, file cache, free (with the key) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::cap::<Msg>(&p, \"Right now\")"
- [x] Graphics may use up to: the size, a slider with its marks (4 GB … Linux's own limit … 12), the processor always keeps 4 GB, less on 8 GB devices, memory given back when the game closes (AMD's GTT through ttm.pages_limit and amdgpu.gttsize; Intel's needs no limit and says so) (needs testing on a device) — hosts/hearth-ui/apps/memory/system/hearth-memory-root: "def mem_args(gb):"
- [x] RESTART: "A new limit is used after a restart", Later, Restart now; the old setting kept in the boot menu as "Hearth OS (memory as before)", the next start goes back to it if the new one doesn't start; never restarts by itself (needs testing on a device) — hosts/hearth-ui/apps/memory/system/hearth-memory-root: "BEFORE_TITLE = 'Hearth OS (memory as before)'"
- [x] GAMES ARE TOLD THE REAL AMOUNT: each game with what it did before and now (FIXED / AS IS), through Mesa's own per-game radv_enable_unified_heap_on_apu in ~/.drirc (needs testing on a device) — hosts/hearth-ui/apps/memory/src/games.rs: "radv_enable_unified_heap_on_apu"
- [x] THE SAME ON EVERY DEVICE: each device and what it does (up to N of N GB, the card and RAM lend); it works out each device's graphics (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::h2::<Msg>(&p, \"The same on every device\")"
- [x] IN GAME MODE: Quick settings › Performance shows the limit and how much graphics is using (the Hearth Sync plugin's Performance · Hearth Memory section) (needs testing on a device) — hosts/decky-hearth-sync/src/memory.tsx: "<PanelSection title=\"Performance · Hearth Memory\">"
- [x] KEEPING IT SAFE: the processor keeps 4 GB, the old start-up setting one boot-menu entry away, turning it off puts everything back after a restart (needs testing on a device) — hosts/hearth-ui/apps/memory/system/hearth-memory-root: "KEEP = 4 * GIB"

## Board 3 (03-your-devices): your devices helping each other

- [x] "<device>, with the help of your other devices"; only your own devices (Hearth Link, your Tailscale account) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "format!(\"{}, with the help of your other devices\", l.device)"
- [x] A card per device: its link (Wi-Fi, Ethernet, Tailscale), its memory bar, LENDING / BORROWING, caches kept on another device or how much it lends (from Hearth Link's memory.status) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/look.rs: "format!(\"Its caches kept on {to}: {}\", gbw(held))"
- [x] WHAT GOES OVER THE NETWORK: shader caches, texture and download caches, AI model files with this device's sizes; running programs' memory never (Wi-Fi drops would freeze the device) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/look.rs: "name: \"Running programs' memory\".into(), size: \"never: Wi-Fi drops would freeze the device\".into()"
- [x] THE LINK NOW: speed and round trip (Hearth Link's own pings and home-network test), faster than, slower than; caches made again if the link drops (needs testing on a device) — hosts/hearth-ui/apps/memory/src/look.rs: "let (faster, slower) = crate::link::compare(mb);"
- [x] SEND THE HEAVY WORK INSTEAD: Forge (done on the strong PC: Forge asks the picked device first), Ithil (her model runs there: Hearth's AI engines list points her Ollama at Hearth Link's local address, which passes her model work to the picked device and answers here, or says she can't be reached with Try again, when the link is down; time there vs here with Compare), shader caches built there overnight (built on your devices with the same graphics, kept on the lender, copied overnight); SENT / TONIGHT (needs testing on a device) — hosts/hearth-ui/apps/memory/src/link.rs: "her model runs on {to}; this device keeps the conversation{times}"
- [x] LENDING AND BORROWING: keeps caches on others (switch), lends memory (switch, kept in the lender's RAM), Lend up to 2/4/8 GB, lends only while plugged in and not playing, Send heavy work to (a device), Over mobile data or hotspot (Never / Ask, with Send now) (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "k::kv(&p, \"This device lends memory\", if link { sw(a, \"lend\", false) } else { sw_off(a) })"
- [x] HOW FAST EACH WAY IS: RAM, the SSD, 2.5 Gb Ethernet, Wi-Fi, a microSD card (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "c = c.push(cap(&p, \"How fast each way is\"));"
- [x] KEEPING IT SAFE: only your own devices, end to end encrypted (Hearth Link, Rel::Mine checked on both sides); a device that leaves takes nothing that can't be remade (caches only); a game starting on the lender takes its memory back first (needs testing on a device) — hosts/hearth-link/src/memlend.rs: "\"A game started: this device took its memory back first\""

## Board 4 (04-controller): the controller

The owner retired every app's separate controller look on Dec 5, 2026 ("remove the controller look from all the apps
they just suck"; docs/archive/checklists/controller-views.md, commit d34e412d0). So this board's own look (the view it
switched to by itself, its notice, its big tiles and its button row) isn't built; what it was for, the whole app with a
controller alone (red flag 21), is:

- [x] A controller works every page of the normal look: the item it's on ringed (focus always visible), the page scrolling to it; the mouse or touch hides the ring (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "fn ring<'a>(a: &App, key: &str, e: E<'a, Msg>) -> E<'a, Msg> {"
- [x] LB / RB change pages; ◀ ▶ change the graphics limit and the "Up to" sizes; A turns a switch or a game on or off; B closes a list or goes back; Y Restart now (only when one is waiting); X turns Hearth Memory off; ⧉ closes (needs testing on a device) — hosts/hearth-ui/apps/memory/src/view.rs: "P::Y => crate::update(a, Msg::Restart),"
- [x] Works in Game Mode too: Quick settings › Performance · Hearth Memory, with Open Hearth Memory (needs testing on a device) — hosts/decky-hearth-sync/src/memory.tsx: "Open Hearth Memory"
