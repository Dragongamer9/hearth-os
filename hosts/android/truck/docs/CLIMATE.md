# The climate buttons

Hearth Truck's climate buttons (the bar, the climate page) press the truck's own: it sends the stereo's broadcast
`UI_NUM_CHWY_UI4_NAVI_sendCarAirKey` with the GM key code in the int extra `CAN_KEY_CODE`, the way the stereo's own
climate bar does (its CAN app, `com.szchoiceway.canbus`, sends `E0 02 <code> 01` then `00` to the CAN box). No root or
Shizuku is needed. The codes were decoded from the stereo's CAN app (hearth-workspace
`hearth-truck/research/2026-12-11-climate-keys`); they're in `data/ClimateKeys.kt` and checked by `StyleTest`.

What's lit comes from the stereo's own climate packet (`CarAirState`, read by `StereoFeed`): lit = on in the truck
right now; `--` until the stereo has sent the climate. Fan, temperature and volume steps repeat every 400 ms while held.

## On the owner's truck (his test of test 89, Dec 11)

His truck has no AUTO, MAX A/C, SYNC, heated or cooled seats, ECO or separate outside air: those buttons are gone
and their codes (21, 24, 16, 11–14, 28, 35) are never sent. Hearth Truck's SYNC is its own: it presses the passenger
temperature buttons (4/5) until the passenger matches the driver, reading the climate after each press, at most 20,
stopping when the passenger's doesn't move.

| Code | Button | On his truck |
|---:|---|---|
| 1 | Power | not tried yet |
| 2 / 3 | Driver temperature down / up | not tried yet |
| 4 / 5 | Passenger temperature down / up | not tried yet |
| 9 / 10 | Fan down / up | not tried yet |
| 19 | MAX defrost | works |
| 20 | Rear defrost | works |
| 23 | A/C | not tried yet |
| 25 | Recirculate | not tried yet |
| 7 | Air to face | did nothing in test 89: now tried once, then MODE steps |
| 8 | Air to feet | did nothing in test 89: now tried once, then MODE steps |
| 33 | Air to face and feet | did nothing in test 89 (the newer GM page sends 80): now tried once, then MODE steps |
| 32 | Air to feet and windshield | not tried yet: tried once, then MODE steps |
| 6 | Front defrost (the Windshield toggle) | **please try**: 18 did nothing; the older GM page sends 6 for every car type but 105/106 |
| 37 / 38 | MODE / MODE back | used inside the air toggles only |

### Feet and Feet + windshield (Dec 11, after "still don't work right")

Both of the stereo's GM climate pages (GMOld/GMCanService and carair/CarAirService `BuickClickEvent`) send 8 for
feet and 32 for feet + windshield, so the codes stay. What was wrong was reading the truck back. The CAN box's climate
message (kind 0x03) carries GM's air mode in data byte 2's low 4 bits; the CAN app turns it into three lights
(`refreshBuickAirInfor`, the same table in both pages), and the lights are the climate page's windshield (Head),
face (Level) and feet (Foot) buttons:

| Code | Lights | Hearth Truck's toggle |
|---:|---|---|
| 0 / 1 / 2 | none / auto direction / MAX defrost | none (2 lights MAX defrost) |
| 3, 8 | feet | Feet |
| 4 | face + feet | Face + feet |
| 5 | face | Face |
| 6 | windshield + face | Feet + windshield (defog) |
| 7 | windshield | Windshield (defrost) |
| 9 | windshield + face + feet | Feet + windshield (defog) |

The 2020 Silverado has five directions (vent, bi-level, floor, defog, defrost) and no windshield + face, and no code
lights windshield + feet alone, so the stereo's words for 6 used to read "Windshield": Feet + windshield could never
match and Windshield lit instead. Now the directions compare GM's code (`GmAir`, `Climate.airMode`), never words. The
truck's own logged message (Dec 11, bridge job can-all1) was `A5 2E 03 07 C3 06 3C 3C 00 00 04`: mode 6. Which of 6/9
is the truck's defog, and whether 8 or 3 is its floor, is the owner's check (StereoTests `AirDirectionTest`).

MODE stepping now waits (up to 2.5 s) for the air direction itself to change, counts only a change of direction (a fan
or temperature change in between no longer reads as "MODE worked"), and stops when the directions have come all the
way round without the one asked for.

The air direction is one row of toggles (Face, Face + feet, Feet, Feet + windshield, Windshield), one lit at a time
from the climate packet. Tapping one: nothing if it's already on; otherwise its own code once, and if the truck's
climate doesn't show it, MODE (37) steps, reading the climate after each press, at most 6, stopping as soon as a press
changes nothing (`driveAirMode`, tested in StyleTests). Every code sent is logged with the climate before and after
(Settings › Help & logs sends it).

From the stereo's code (classes.dex md5 7e391d32…, Dec 11 re-read): the broadcast sends `E0 02 <code> 01`, sleeps
50 ms, then `E0 02 <code> 00`, the same frame the GM climate pages send (they wrap it as `2E E0 02 code press sum`).
The pages' Power uses another frame (`E1 02 01 …`, sendBuickCarKey), so Power through the broadcast may not work.
The older GM page's single air button only cycles its own count (7 → 8 → 32 → 33) without reading the truck.
MAX defrost's light is `bMaxFrontOn`; front defrost's is `bFrontHotOn`.

When this stereo doesn't have the CAN app, every climate button is dimmed and says why, with a button that opens the
stereo's own climate page.
