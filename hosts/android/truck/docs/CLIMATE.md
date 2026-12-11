# The climate buttons

Hearth Truck's climate buttons (the bar, the climate page) press the truck's own: it sends the stereo's broadcast
`UI_NUM_CHWY_UI4_NAVI_sendCarAirKey` with the GM key code in the int extra `CAN_KEY_CODE`, the way the stereo's own
climate bar does (its CAN app, `com.szchoiceway.canbus`, sends `E0 02 <code> 01` then `00` to the CAN box). No root or
Shizuku is needed. The codes were decoded from the stereo's CAN app (hearth-workspace
`hearth-truck/research/2026-12-11-climate-keys`); they're in `data/ClimateKeys.kt` and checked by `StyleTest`.

What's lit comes from the stereo's own climate packet (`CarAirState`, read by `StereoFeed`): lit = on in the truck
right now; `--` until the stereo has sent the climate. Fan, temperature and volume steps repeat every 400 ms while held.

| Code | Button | Tried on the truck |
|---:|---|---|
| 1 | Power | not yet |
| 2 / 3 | Driver temperature down / up | not yet |
| 4 / 5 | Passenger temperature down / up | not yet |
| 7 | Air to face | not yet |
| 8 | Air to feet | not yet |
| 9 / 10 | Fan down / up | not yet |
| 11 / 12 | Driver seat heat / cool | not yet |
| 13 / 14 | Passenger seat heat / cool | not yet |
| 16 | SYNC (Dual) | not yet |
| 18 | Front defrost | **not yet tried on your truck**: the stereo's older GM page sends 6, the newer 18; Hearth Truck sends 18 and says so when pressed |
| 19 | MAX defrost | not yet |
| 20 | Rear defrost | not yet |
| 21 | AUTO | not yet |
| 23 | A/C | not yet |
| 24 | MAX A/C | not yet |
| 25 | Recirculate | not yet |
| 28 | ECO | not yet |
| 32 | Air to windshield and feet | not yet |
| 33 | Air to face and feet | **not yet tried on your truck**: the older GM page sends 33, the newer 80; Hearth Truck sends 33 and says so when pressed |
| 35 | Outside air | not yet |
| 37 / 38 | MODE / MODE back | not yet |

Also unproven: which packet flag is MAX defrost (`bFrontHotOn` is used; `bMaxFrontOn` is front defrost, as before),
and that SYNC's light is `bDualOn`. Try one button at a time with the owner, watching what the truck does.

When this stereo doesn't have the CAN app, every climate button is dimmed and says why, with a button that opens the
stereo's own climate page.
