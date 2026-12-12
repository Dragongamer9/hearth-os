# Hearth Truck

The head unit app for a 2020 Chevy Silverado 2500 HD (6.6 L gas, Crew Cab, 8 ft long bed) on a 17.2" portrait
Android 14 screen, in Hearth OS's looks. Part of [Hearth OS](https://hearthos.fun).

- **Gauges**: speed, rpm, coolant, transmission, oil, battery, fuel, with warnings (said out loud if you like).
- **Your truck**: a 3D truck in your paint colour; doors, tailgate and hood open on it as they open on the truck.
  Tires, lights, drive mode and trailer.
- **Trouble codes**: what each code means in plain words, how serious it is, a copy for the shop, and clearing.
- **Trip & fuel**: trips, mpg (empty and towing), fill-ups, cost per mile; trips on a map; recordings of any readings.
- **Towing** and **Upkeep** (reminders by miles).
- **The new look** (docs/mockups/checklists/hearth-truck-new-look.md): Settings › Style (and Quick settings) picks
  the main screen's **Layout**, the **Bottom bar** and the **Colors**, each on its own, with live pictures. The bar
  folds the stereo's two bottom bars into one (Home, Back, Apps, the truck's climate buttons and the volume) and the
  stereo's own bars hide while Hearth Truck is in front (Hide the stereo's bars). The climate page presses the truck's
  own buttons (docs/CLIMATE.md). Colors: each style's own, the 17 looks from before, or your own five colors.
- **Theater** (docs/THEATER.md, "The truck"): your video sites' shows and movies in rows, played on the site with the
  ad and pop-up blocker; Pause video while driving (Settings › Theater, on when it comes) covers the picture while the
  truck moves and keeps the sound. Shared with Hearth TV: `hosts/android-shared/hearth-theater`.
- **Settings**: style, warnings, home screen, Theater, and updates.

- **Hearth Stream** (Laptop page, top): any of your PCs full screen on the head unit, through Hearth Link (carried in
  the APK, kind `truck`): pair once with a 6-digit code typed on the PC, then Play; or from a PC, PC Remote Play ›
  My PCs › Your truck. Touch is the PC's mouse, a controller paired to the screen plays. The player is shared with
  Hearth TV (`hosts/android-shared/hearth-stream`). See docs/HEARTH-STREAM.md, "The truck".
- **Laptop** and **Xbox** (older, until Sunshine is taken out): the laptop's screen full screen on the head unit, from its Sunshine (Settings › Remote play
  on the laptop), with Moonlight's own streaming core (GPL-3.0, fetched at build time by `truck/tools/fetch-moonlight.sh`).
  Pair once with a PIN typed on the laptop. The Xbox comes through the Elgato on the laptop.

Remote start needs a remote start module in the truck, so its page says so and keeps its controls greyed.

## Where the readings come from

1. The CAN box that came with the screen. Settings › Find truck data looks for it and makes a report of what it
   found (serial lines, the box's settings and raw bytes) so its messages can be decoded.
2. A Bluetooth OBD-II adapter (ELM327 and the like) as the backup: standard readings, GM's transmission
   temperature, and trouble codes.
3. The screen's GPS for the map, where you parked, and speed when nothing else has it.

## Updates

The app updates itself from this repo's GitHub releases tagged `truck-<version>` (never marked as the latest release, so Hearth OS's own updates aren't affected): Settings › Updates, **Main** (finished releases) or **Test**
(prereleases). Each download is checked against the release's `SHA256SUMS.txt` before Android's installer asks you to
confirm; a failed check installs nothing.

Versions follow Hearth OS's app numbers, MAJOR.SMALL.N (the Hearth OS version it's for, then this app's update count
on it), set in `VERSION` by the owner.

## Building

Built and tested in GitHub Actions only (`.github/workflows/hearth-truck.yml`, Gradle project `hosts/android`, module `:truck`): unit tests, the APK, and a picture of every
page from an emulator. Releases are made by hand from Actions (Run workflow › Main or Test) with the owner's go-ahead,
and need the signing key secrets (the same `ANDROID_KEYSTORE_*` secrets as Hearth for Android) so every update installs over the last.

three.js (for the 3D truck) is fetched at build time by `truck/tools/fetch-three.sh` and isn't kept in git.
