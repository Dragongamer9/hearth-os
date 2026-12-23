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
- [x] Windows 11 look: account (picture, name, Administrator and the PC's name) and Find a setting (Y) at the top — hosts/hearth-ui/apps/settings/src/frame.rs: "\"Administrator\" } else { \"Standard account\" }"
- [x] Big rows: icon, title, a line under it, the value or switch or chooser on the right, › for pages — hosts/hearth-ui/apps/settings/src/widgets.rs: "pub fn wrow<'a, M: Clone + Send + 'static>"
- [x] The orange ring on the focused row; group titles over groups of rows — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "// each group of rows under its title"
- [x] Controller hints along the bottom: A Select, B Back, Y Find a setting, LB/RB Previous / next section, ☰ Close — hosts/hearth-ui/apps/settings/src/frame.rs: "\"Previous / next section\""
- [x] Side list: Windows 11's sections in order: Home, System, Bluetooth & devices, Network & internet, Personalization, Apps, Accounts, Time & language, Gaming, Accessibility, Privacy & security, Updates (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] Then a "Hearth" divider and one section per Hearth feature: Game Mode, Remote play & desktop, Your devices, AI, Home server, Couch Desk and Away, Memory, Hearth Store, Logitech G15, Help & logs — hosts/linux/desktop/shell/settings-pages.js: "group: \"hearth\""
- [x] The side list scrolls like Windows 11's when it doesn't fit — hosts/hearth-ui/apps/settings/src/frame.rs: "edit(\"cats\", scrollable(cats).id(RAIL).height(Length::Fill).into())"
- [x] The standard sections hold only standard PC settings; nothing Hearth adds is inside them (red flag 24) (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"

## 1. System
- [x] Display, Sound, Notifications, Power & battery, Storage, Startup, About, each with its value on the right — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "id: \"system\""
- [x] The note: where the Hearth items moved (Remote desktop, Memory, Couch Desk and Away, Install Hearth) (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"

## 2. Remote play & desktop
- [x] "This PC can be played from your devices" with how (Tailscale only, Sunshine, the encoder, who's connected) and Open PC Remote Play — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "This PC can be played from your devices"
- [x] Play this PC from elsewhere: Remote play (switch), Who can connect, Turn the screen off while I play (switch) — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Turn the screen off while I play\""
- [x] Use this PC's desktop: Remote desktop (switch), Who's connected — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Who's connected\""
- [x] Play your other PCs from here: PC Remote Play with how many PCs and how many are on — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"PC Remote Play\""

## 3. Your devices (Tailscale and Hearth Link as one list)
- [x] Tailscale signed in as <account>, how many devices, every Hearth one paired, new ones pair by themselves, Sign out — hosts/hearth-ui/apps/settings/src/cats/link.rs: "Tailscale signed in as {acct}"
- [x] Every device on your Tailscale account in one list: icon by kind, name, what it is and whether it's paired, On / Off — hosts/hearth-ui/apps/settings/src/cats/link.rs: "Your Tailscale devices"
- [x] Mine / Family / Friend on each Hearth device (your choice wins, whatever account it's signed in to; never changed by itself) — hosts/hearth-ui/apps/settings/src/cats/link.rs: "\"tailnet-kind\""
- [x] Wake on a device that's off and can be woken — hosts/hearth-ui/apps/settings/src/cats/link.rs: "\"Wake it\""
- [x] A device with no Hearth on it shown as that (no Mine / Family / Friend) — hosts/hearth-ui/apps/settings/src/cats/link.rs: "no Hearth on it, so nothing to pair"
- [x] Pairing and sharing: Pair my Tailscale devices by themselves (switch), Pair with a code — hosts/hearth-ui/apps/settings/src/cats/link.rs: "Pair my Tailscale devices by themselves"

## 4. Game Mode
- [x] Starting: Start this PC in (chooser), Startup animation (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] Steam and Decky: Steam Game Mode and Decky, Add non-Steam games by themselves (switch) (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] How games run: Performance, Graphics memory, Controller and handheld — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Controller and handheld\""

## 5. Help & logs
- [x] "Everything is working" (or what's wrong) with the last log sent and Send logs — hosts/linux/desktop/shell/hearth-settings-values: "Everything is working"
- [x] Logs: Send logs, Logs app, Problem history — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Problem history\""
- [x] Getting Hearth back: Previous version, Restart without your system changes, Install Hearth or make a Recovery USB — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Restart without your system changes\""
- [x] Player count (switch) — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "\"Player count\""

## 6. Search
- [x] "Results for "<word>"" with each result's icon, title, line, the word marked, and where it lives (Hearth › section, or the standard section) — hosts/hearth-ui/apps/settings/src/frame.rs: "Results for"
