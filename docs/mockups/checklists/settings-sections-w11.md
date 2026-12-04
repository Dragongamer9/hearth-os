# Settings: every Hearth feature in its own section, Windows 11 style (approved Dec 3, 2026)

The owner, Dec 3: "ANYthing we add dosnt need to be mixed into other setting menus, It Needs Dedicated own section,
hard trybing to find it while its all mixed together" (red flag 24), "Both link and Tail scale need to be connected cant
have them 2 diffrent things", "need to be able to move them to the friends or family", "even if im signed into thiers",
"make sure it in the windows 11 style", then "looks good". Built in both Settings apps: Settings in Rust
(hosts/hearth-ui/apps/settings) and Mantel's (hosts/linux/desktop/shell Set*.qml). Ships as Store updates of the
Settings app and Mantel. Sources: hearth-workspace hearth/mockups/2026-12-03-settings-sections-w11.

Mockups: settings-sections-w11/settings-1-system.png, settings-sections-w11/settings-2-remote.png, settings-sections-w11/settings-3-devices.png, settings-sections-w11/settings-4-game.png, settings-sections-w11/settings-5-help.png, settings-sections-w11/settings-6-search.png
Release: next

## The look and the side list (every board)
- [ ] Windows 11 look: account (picture, name, Administrator and the PC's name) and Find a setting (Y) at the top
- [ ] Big rows: icon, title, a line under it, the value or switch or chooser on the right, › for pages
- [ ] The orange ring on the focused row; group titles over groups of rows
- [ ] Controller hints along the bottom: A Select, B Back, Y Find a setting, LB/RB Previous / next section, ☰ Close
- [ ] Side list: Windows 11's sections in order: Home, System, Bluetooth & devices, Network & internet, Personalization, Apps, Accounts, Time & language, Gaming, Accessibility, Privacy & security, Updates
- [ ] Then a "Hearth" divider and one section per Hearth feature: Game Mode, Remote play & desktop, Your devices, AI, Home server, Couch Desk and Away, Memory, Hearth Store, Logitech G15, Help & logs
- [ ] The side list scrolls like Windows 11's when it doesn't fit
- [ ] The standard sections hold only standard PC settings; nothing Hearth adds is inside them (red flag 24)

## 1. System
- [ ] Display, Sound, Notifications, Power & battery, Storage, Startup, About, each with its value on the right
- [ ] The note: where the Hearth items moved (Remote desktop, Memory, Couch Desk and Away, Install Hearth)

## 2. Remote play & desktop
- [ ] "This PC can be played from your devices" with how (Tailscale only, Sunshine, the encoder, who's connected) and Open PC Remote Play
- [ ] Play this PC from elsewhere: Remote play (switch), Who can connect, Turn the screen off while I play (switch)
- [ ] Use this PC's desktop: Remote desktop (switch), Who's connected
- [ ] Play your other PCs from here: PC Remote Play with how many PCs and how many are on

## 3. Your devices (Tailscale and Hearth Link as one list)
- [ ] Tailscale signed in as <account>, how many devices, every Hearth one paired, new ones pair by themselves, Sign out
- [ ] Every device on your Tailscale account in one list: icon by kind, name, what it is and whether it's paired, On / Off
- [ ] Mine / Family / Friend on each Hearth device (your choice wins, whatever account it's signed in to; never changed by itself)
- [ ] Wake on a device that's off and can be woken
- [ ] A device with no Hearth on it shown as that (no Mine / Family / Friend)
- [ ] Pairing and sharing: Pair my Tailscale devices by themselves (switch), Pair with a code

## 4. Game Mode
- [ ] Starting: Start this PC in (chooser), Startup animation
- [ ] Steam and Decky: Steam Game Mode and Decky, Add non-Steam games by themselves (switch)
- [ ] How games run: Performance, Graphics memory, Controller and handheld

## 5. Help & logs
- [ ] "Everything is working" (or what's wrong) with the last log sent and Send logs
- [ ] Logs: Send logs, Logs app, Problem history
- [ ] Getting Hearth back: Previous version, Restart without your system changes, Install Hearth or make a Recovery USB
- [ ] Player count (switch)

## 6. Search
- [ ] "Results for "<word>"" with each result's icon, title, line, the word marked, and where it lives (Hearth › section, or the standard section)
