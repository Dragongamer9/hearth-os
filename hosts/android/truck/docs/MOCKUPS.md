# The mockups and where each part is built

The 16 approved boards are in the private hearth-workspace repo, `hearth-truck/mockups/2026-12-04-head-unit/`
(head-unit.html boards 1–2, more-screens.html boards 3–8, ideas-screens.html boards 9–16, looks.html the looks).
Ticked when the page is built; each still needs its CI picture checked against its board, and testing in the truck. Board numbers follow the order in the mockup files.

Release: 1.18.1

- [x] 1 Gauges — app/.../ui/pages/Gauges.kt: GaugesPage (needs testing in the truck)
- [x] 2 Find truck data — ui/pages/FindData.kt: CAN box, report, OBD-II pairing, where each reading comes from
- [x] 3 Your truck (3D, doors) — ui/pages/TruckPage.kt + assets/truck/truck.html
- [x] 4 Trouble codes — ui/pages/Codes.kt
- [x] 5 Trip & fuel — ui/pages/Trip.kt
- [x] 6 Settings — ui/pages/Settings.kt (looks, warnings, home screen, updates Main/Test)
- [x] 7 Towing — ui/pages/TowingUpkeep.kt: TowingPage
- [x] 8 Upkeep — ui/pages/TowingUpkeep.kt: UpkeepPage
- [x] 9 First start — ui/pages/FirstStart.kt
- [x] 10 Trips on the map — ui/pages/MapRecordings.kt: MapPage (drawn from GPS, no street map yet)
- [x] 11 Recordings — ui/pages/MapRecordings.kt: RecordingsPage
- [x] 12 Home screen — ui/pages/More.kt: HomePage
- [x] 13 Laptop — ui/pages/LaptopXbox.kt + stream/ (Moonlight's core: pair with a PIN, the laptop's Desktop full screen) (needs testing in the truck)
- [x] 14 Xbox — ui/pages/LaptopXbox.kt: XboxPage (the Elgato on the laptop, streamed) (needs testing in the truck)
- [ ] 15 Remote start — greyed with the reason until a remote start module is in the truck
- [x] 16 Looks — ui/Looks.kt (11 Hearth OS looks)
