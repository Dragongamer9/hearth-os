# Hearth Truck: everything fits, no scrolling (approved Dec 6, 2026)

The owner, Dec 6: "Make me [mockups] were everything fits on the screens NO scrolling down to see stuff", then
"Make it". Drawn in the space Hearth Truck really gets on the head unit (above the stereo's own two bottom bars).
Sources: hearth-workspace hearth-truck/mockups/2026-12-06-fit.

Mockups: hearth-truck-fit/fit-1.jpg, hearth-truck-fit/fit-2.jpg, hearth-truck-fit/fit-3.jpg, hearth-truck-fit/fit-4.jpg, hearth-truck-fit/fit-5.jpg
Release: next

## Every page
- [x] Drive, Your truck, Health check, Trip & fuel and Maps never scroll: a page taller than the space is drawn smaller until it fits (never below half size) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Parts.kt: "fun FitPage("
- [x] Drive uses it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "FitPage(12) {"
- [x] The other four use it — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Trip.kt: "dev.hearthos.truck.ui.FitPage(10) {"

## Board 1: Drive
- [x] The speed ring between the turn signals, the outside temperature over it, the Gauge / GPS toggle under the speed — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "SpeedDial(r, towing, Modifier.fillMaxWidth(0.78f)"
- [x] Coolant, transmission, oil pressure and battery in one row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "FxStat(\"Battery\""
- [x] The truck (doors, tires, something behind) beside fuel and climate — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "the truck and its doors beside fuel and climate"
- [x] This trip (miles, mpg) and the trouble codes in one line — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/Future.kt: "this trip and the codes in one line"

## Board 2: Your truck
- [x] The outline with callouts at the top (futuristic looks; "locked" isn't shown: the truck doesn't report the locks) — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "fun TruckOutline("
- [x] Battery, oil life and odometer in one row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "battery, oil life and odometer in one row"
- [x] Every status in a two-column grid — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "every status in two columns"
- [x] Towing and Upkeep as one-line links — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/TruckPage.kt: "Pill(\"Towing\", modifier = Modifier.weight(1f))"

## Board 3: Health check
- [x] The code radar and readiness side by side — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "the code radar and readiness side by side"
- [x] The VIN on one line — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "Pair2(\"VIN\", it)"
- [x] Read again, Copy for the shop, Clear codes… in one row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Codes.kt: "Pill(\"Read again\", enabled = connected, modifier = Modifier.weight(1f), onClick = read)"

## Board 4: Trip & fuel
- [x] This trip, this month and range in one row — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Trip.kt: "this trip, this month and range in one row"
- [x] The last three fill-ups, each with Total / Per gallon — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Trip.kt: "fills.takeLast(3)"
- [x] Trips on the map and Recordings as one-line links — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Trip.kt: "Pill(\"Trips on the map\""

## Board 5: Maps
- [x] The next turn under the map (and on the gauge strip), from Google Maps' or Waze's navigation notification — hosts/android/truck/src/main/java/dev/hearthos/truck/data/NavListener.kt: "fun turnFrom("
- [x] The three maps apps side by side and the gauge strip switch — hosts/android/truck/src/main/java/dev/hearthos/truck/ui/pages/Maps.kt: "the three maps apps side by side"
