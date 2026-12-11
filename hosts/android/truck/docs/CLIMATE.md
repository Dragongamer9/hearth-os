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
