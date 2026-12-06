# Hearth Memory (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-hearth-memory)

Mockups: hearth-memory/01-this-pc.png, hearth-memory/02-handheld.png, hearth-memory/03-your-devices.png, hearth-memory/04-controller.png
Release: later

The owner, Dec 1: unified memory "were the GPU can tap into system ram and cpu can tap into GPU ram", usable and
testable on any of his devices, and a device "stream data to another pcs ram and use it and could stream it back
with WiFi"; then "Looks good, Remember to make sure they have a handheld version as well it can switch to if it
detects a controller" and "thoes mockups look good do it". A new Hearth Store app people Get (never built in, red flag
15), main and test channels from the Store (red flag 13), off until turned on. Red flags 2 and the freeze rule: the
card always gets its memory back first, the processor always keeps 4 GB, running programs' memory never goes over the
network, the graphics limit (a start-up setting) keeps the old one in the boot menu and never restarts by itself.

## Every board

- [ ] HM mark, Hearth Memory, the page's subtitle, This PC / Your devices / Settings tabs (the page's own picked), – ▢ ✕
- [ ] YOUR DEVICES on the left: each device with its graphics and memory (its own GB or shared GB), this one marked
- [ ] The credit at the bottom right of each board

## Board 1 (01-this-pc): a PC with its own graphics card

- [ ] WHAT THIS PC HAS: the card and the RAM borrowing each other's spare memory, slower than its own, used as overflow
- [ ] HOW FAST: the card's own memory, the PC's RAM, through the card's slot, the SSD (swap)
- [ ] "One pool: N GB" with ON; "N GB of RAM and N GB on the card, each lending the other what it isn't using"
- [ ] THE PC'S RAM: size, in use, a bar of apps and games, file cache, lent to the card, free (with the key)
- [ ] The middle: RAM overflow → card (GB), card overflow → RAM (GB), "Moved through the card's slot at up to N GB/s"
- [ ] THE CARD'S MEMORY: size, in use, a bar of games, the desktop, lent to the RAM (with the key)
- [ ] The last 10 minutes: memory moved each way as two lines, with the key
- [ ] What happened: a game that wanted more than the card has (how much went to RAM, its fps, the card given back first); an AI model split across both
- [ ] BORROWING: RAM may borrow from the card (switch, Up to 2/4/6/8 GB, only memory the card isn't using, faster than the SSD); Games may borrow RAM (switch, Up to 4/8/12 GB); AI models may use both (switch: Ithil, Forge, Colibri)
- [ ] KEEPING IT SAFE: a game starts and the card gets its memory back first; never more than half the card's spare memory; a graphics driver hiccup sends RAM overflow to the SSD at once and tells you; turns itself off if anything looks wrong, tells you why, one tap back on
- [ ] A HEARTH STORE APP: off until you turn it on; needs no restart on this PC

## Board 2 (02-handheld): shared memory (handhelds and built-in graphics)

- [ ] WHAT THIS DEVICE HAS: one memory for both, Linux's limit and the BIOS slice that games mistake for the VRAM
- [ ] "N GB, shared by the processor and the graphics" with ON
- [ ] RIGHT NOW: the game running, a bar of set aside by the BIOS, graphics, processor, file cache, free (with the key)
- [ ] Graphics may use up to: the size, a slider with its marks (4 GB … Linux's own limit … 12), the processor always keeps 4 GB, less on 8 GB devices, memory given back when the game closes
- [ ] RESTART: "A new limit is used after a restart", Later, Restart now; the old setting kept in the boot menu as "Hearth OS (memory as before)", the next start goes back to it if the new one doesn't start; never restarts by itself
- [ ] GAMES ARE TOLD THE REAL AMOUNT: each game with what it did before and now (FIXED / AS IS)
- [ ] THE SAME ON EVERY DEVICE: each device and what it does (up to N of N GB, the card and RAM lend); it works out each device's graphics
- [ ] IN GAME MODE: Quick settings › Performance shows the limit and how much graphics is using
- [ ] KEEPING IT SAFE: the processor keeps 4 GB, the old start-up setting one boot-menu entry away, turning it off puts everything back after a restart

## Board 3 (03-your-devices): your devices helping each other

- [ ] "<device>, with the help of your other devices"; only your own devices (Hearth Link, your Tailscale account)
- [ ] A card per device: its link (Wi-Fi, Ethernet, Tailscale), its memory bar, LENDING / BORROWING, caches kept on another device or how much it lends
- [ ] WHAT GOES OVER THE NETWORK: shader caches, texture and download caches, AI model files with sizes; running programs' memory never (Wi-Fi drops would freeze the device)
- [ ] THE LINK NOW: speed, round trip, faster than, slower than; caches made again if the link drops
- [ ] SEND THE HEAVY WORK INSTEAD: Forge (done on the strong PC, time here vs there), Ithil (her model runs there), shader caches built there overnight; SENT / TONIGHT
- [ ] LENDING AND BORROWING: keeps caches on others (switch), lends memory (switch), Lend up to 2/4/8 GB, lends only while plugged in and not playing, Send heavy work to (a device), Over mobile data or hotspot (Never / Ask)
- [ ] HOW FAST EACH WAY IS: RAM, the SSD, 2.5 Gb Ethernet, Wi-Fi, a microSD card
- [ ] KEEPING IT SAFE: only your own devices, end to end encrypted; a device that leaves takes nothing that can't be remade; a game starting on the lender takes its memory back first

## Board 4 (04-controller): the controller view

- [ ] Switches to the controller view by itself when a controller is used, and back with the mouse or touch; "A controller was found: Hearth Memory switched to its controller view · the mouse or touch switches back"
- [ ] The header: the mark, Hearth Memory, the device and its memory; LB / RB and This device / Your devices / Settings
- [ ] RIGHT NOW: the game and the memory bar, free, the processor keeps 4 GB
- [ ] Graphics may use up to: big size and slider, ◀ ▶ to change, used after a restart, old setting in the boot menu
- [ ] Games told the real amount (rows)
- [ ] Needs a restart: Restart now (Y); never restarts by itself
- [ ] YOUR DEVICES: caches kept on another device, heavy work sent (switch)
- [ ] KEEPING IT SAFE (three lines)
- [ ] The button row: A Select, B Back, ◀ ▶ Change, Y Restart now, X Turn off, LB RB Pages
- [ ] Works in Game Mode too
