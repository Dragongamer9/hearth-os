# Hearth Truck: the futuristic looks (approved Dec 6, 2026)

The owner, Dec 6: "Make some mockups for me, I want it to look amazing and futuristic", "This look good make me 5 more
styles", "All the looks"; and of the stereo's two bottom bars (its buttons and climate): "If we can intigrate that into
the app that would be amazing, it takes up so much space". Hearth Truck (hosts/android/truck), shipped as its own test
and main updates from GitHub. Sources: hearth-workspace hearth-truck/mockups/2026-12-06-futuristic.

Mockups: hearth-truck-future/truck-future-1.jpg, hearth-truck-future/truck-future-2.jpg, hearth-truck-future/truck-future-3.jpg, hearth-truck-future/truck-future-4.jpg, hearth-truck-future/truck-future-5.jpg, hearth-truck-future/truck-style-6.jpg, hearth-truck-future/truck-style-7.jpg, hearth-truck-future/truck-style-8.jpg, hearth-truck-future/truck-style-9.jpg, hearth-truck-future/truck-style-10.jpg
Release: next

## The looks (boards 1, 6–10), in Settings › Looks
- [x] Aurora (board 1): deep blue, ice-blue speed light, violet-to-red RPM, glass cards, a faint grid — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Looks.kt: "future(\"aurora\", \"Aurora\""
- [x] Daylight glass (board 6): frosted white, navy numbers, blue and teal light — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Looks.kt: "future(\"daylight\", \"Daylight glass\""
- [x] Synth horizon (board 7): sunset over a glowing grid floor, pink and orange — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "if (fx.synthFloor)"
- [x] Carbon & ember (board 8): carbon fiber, Hearth orange, bold italic numbers — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "if (fx.carbon)"
- [x] Night HUD (board 9): green line art on black, amber warnings, monospace numbers — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "if (fx?.mono == true) FontFamily.Monospace"
- [x] Liquid chrome (board 10): pearl and chrome glass — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Looks.kt: "future(\"chrome\", \"Liquid chrome\""
- [x] Glass cards and the floating glass tab bar in every futuristic look (the tab bar is now the new look's bar, Dec 11) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/bar/Bar.kt: "fun barBrush(l: Look): Brush"

## Board 1: Drive
- [x] Turn signals lit at the top left and right, the outside temperature between them — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "°F outside"
- [x] The speed ring: glowing arc 0–100 mph over 270°, ticks every 2 mph, the bright tip — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "fun SpeedDial("
- [x] RPM on the outer ring (violet to red), the speed big and thin with MPH under it, the gear and RPM below — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "\"%,d rpm\".format"
- [x] Your truck from above: doors, tailgate and hood lit by state, tire pressures at the corners, rear sensor arcs — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "fun TruckTop("
- [x] Coolant, transmission and oil pressure cards with their state and the last few minutes as a line — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "fun Sparkline("
- [x] Fuel (%, gallons) with its bar, and the climate (temperature, A/C, Auto, fan, where the air goes) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "\"Climate\", if (c.ac) \"A/C\""
- [x] Range in miles beside the fuel (needs the trip's mpg) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "range in miles beside the fuel"

## Board 2: Your truck
- [x] The glowing side outline with callouts pinned to parts that have something to say (codes, doors, tires) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "fun TruckOutline("
- [x] Every status in one list: doors and lock, tailgate and hood, lights, drive, battery, oil life, odometer, trailer (the lock isn't shown: the truck doesn't report it) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "every status in two columns"

## Board 3: Health check
- [x] The radar sweep with the code count in the middle — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "fun CodeRadar("
- [x] Each code in plain words with how serious, safe to drive and when it set (freeze frame) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "When it set: "
- [x] Emissions readiness as a two-column checklist — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "two-column checklist"
- [x] Read again, Copy for the shop, Clear codes… as one row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "Pill(\"Read again\", enabled = connected, modifier = Modifier.weight(1f), onClick = read)"

## Board 4: Towing, running hot
- [ ] The whole screen warms to amber, the warning with what to do at the top
- [ ] The hot reading huge in the middle with its warning level and how fast it's climbing
- [ ] Speed, coolant and towing mpg cards
- [ ] The grade ahead (next 4 mi)

## Board 5: One bar
- [ ] Hearth Truck full screen with the stereo's two bars hidden
- [ ] Home and Back in Hearth Truck's own bar
- [ ] The climate in the bar (temperature, fan) opening a row: A/C, defrost, air direction, fan − / +, recirculate, sent the way the stereo sends them
- [ ] Volume in the bar
