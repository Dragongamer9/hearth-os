# Hearth Windows Apps (approved Nov 30, 2026; sources: hearth-workspace hearth/mockups/2026-11-30-windows-apps)

Mockups: windows-apps/01-apps.png, windows-apps/02-desktop.png, windows-apps/03-hidden-windows.png
Release: next

The owner, Nov 30: Hearth's own WinBoat without the sluggishness ("allot of apps run very sluggish, if we could fix
that it would be amazing"), apps on the regular desktop "without needing to use a browser or screen share", the
graphics card shared, not handed off ("windows and linux both use it"), "Needs to work on Nvidia, AMD and Intel
Intigrated and Graphics cards"; then "hell yeah lets do it". A new Hearth Store app people Get (never built in,
red flag 15), main and test channels from the Store (red flag 13). The boards' top bar and wallpaper are the desktop's.
First: prove the shared graphics on the owner's RTX 5070 PC (virtio-gpu Venus; docs/HEARTH-WINDOWS-APPS.md).

## Board 1 (01-apps): Your apps

### Title bar
- [ ] WA mark, Hearth Windows Apps, "· Windows programs on your desktop, at full speed"
- [ ] Your apps / Get a program / Hidden Windows / Settings tabs (the page's own picked)
- [ ] ＋ Add a Windows program, – ▢ ✕

### Left
- [ ] Find an app
- [ ] SHOW: All apps, Runs at full speed (Wine), Needs real Windows, Running now, each with its count
- [ ] Drop a .exe or .msi here: tried with Wine first, only to the hidden Windows if it won't run there, and you're told why
- [ ] HOW IT DECIDES: Wine (straight on the PC and its card, no VM, no streaming); Hidden Windows (real Windows, only for what Wine can't run, on the same graphics card, its windows on the desktop)

### Your Windows apps (middle)
- [ ] "Your Windows apps" and "Each opens in its own window on the desktop, in the menu and the taskbar like any app"
- [ ] A card per app: its mark, name, running (with its file) or last used, WINE or WINDOWS
- [ ] The line on how it runs: "Runs at full speed", what it needed added by itself (Visual C++ 2008), what doesn't work and why it needs Windows
- [ ] ▶ Open (or Show it when it's running), Try it in Windows / Try it with Wine again, ⋯
- [ ] A USB device handed to Windows while its app is open (Elgato 4K Capture Utility)

### Right
- [ ] Running now: each running app with WINE or WINDOWS
- [ ] HIDDEN WINDOWS: AWAKE, for which app and since when; memory set aside, cores it may use, frames a second
- [ ] "Graphics: shares your RTX 5070 with the desktop · nothing handed off"; sleeps by itself 2 min after its last app closes and gives the memory back
- [ ] One card for both: how it works (DirectX and OpenGL become Vulkan, run on the card's own Linux driver), Nvidia, AMD and Intel, cards and built-in graphics; the card's tags (name, Vulkan version, SHARED)
- [ ] YOUR FILES: Home, Documents, Downloads and Pictures the same folders in every Windows app

## Board 2 (02-desktop): on your desktop
- [ ] A Wine app (Paint.NET) as its own window on the desktop, "Wine · full speed" on its title bar
- [ ] A hidden Windows app (Fusion 360) as its own window on the desktop, "Hidden Windows · shares the RTX 5070" on its title bar: move it, snap it, alt-tab to it; no browser, no remote screen
- [ ] Both next to Linux apps (Files opening their files in them)
- [ ] Both in the taskbar, running ones marked; the top bar names the app in front
- [ ] Drawn on the same graphics card as the desktop

## Board 3 (03-hidden-windows): the hidden Windows

### Getting it ready
- [ ] Only the first time an app needs it; Wine apps never wait
- [ ] The steps with their state: Windows 11 from Microsoft (checked), put on by itself (no questions), the graphics driver that shares your card, your folders and the app link, the app's installer
- [ ] The progress bar, time left, "you can keep using the PC"
- [ ] WINDOWS LICENCE: your own key or unactivated; the key kept in the system's password store, never in a file
- [ ] WHERE IT LIVES: ~/Hearth/Windows, used and the most it may grow to; snapshots before each Windows update, Go back any time

### Graphics
- [ ] The card shared with the desktop (name, memory, its Linux driver, Vulkan version, IN USE); nothing handed off
- [ ] WORKS THE SAME ON: Nvidia (RTX 20 and newer, Nvidia's driver), AMD (Radeon cards and built-in, RADV), Intel (Arc and built-in Iris Xe and UHD, ANV)
- [ ] Graphics memory Windows may use 2 / 4 / 6 / 8 GB; built-in graphics share the PC's memory: on 8 GB it's kept at 2 GB and you're told why
- [ ] Picture to your desktop 30 fps / 60 fps / your screen's rate; encoded and decoded by the card, never on the network
- [ ] WHAT IT RUNS WELL: CAD, Office and add-ins, Adobe, older and lighter games; games faster through Proton; anti-cheat games refuse any virtual Windows

### Power and memory
- [ ] Memory 4 / 6 / 8 / 12 GB, Processor cores 4 / 8 / 12 / All but 4
- [ ] Sleep when no app needs it Right away / After 2 min / Never; In Game Mode Sleep / Keep it awake; asleep it uses no memory or graphics, wakes in about 8 s
- [ ] YOUR FOLDERS IN WINDOWS: Home · Documents · Downloads · Pictures, the games drive, everything else, each with its switch
- [ ] USB DEVICES: to Windows while its app is open, stays with Linux, shared (a controller)
- [ ] IF IT WON'T START: the Wine apps and the desktop never depend on it; its last good snapshot kept; Send logs includes what happened
