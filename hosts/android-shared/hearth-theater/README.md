# Hearth Theater for Android (shared)

The parts of Hearth Theater (docs/THEATER.md) that Hearth TV (hosts/android-tv) and Hearth Truck (hosts/android/truck)
share, so there is one copy of each. Each app adds `src/main/java` (and `src/test/java` for the tests) to its own
source folders, like `../hearth-stream`.

- `AdBlock.kt`: the ad and tracker blocker and the page cleaner that takes other sites' layers (scan this QR code, VPN
  deals) off a video. Its list is built by `adblock/build-list.sh` from `adblock/curated.txt` plus two free public lists.
- `WebNav.kt`: where a website in Theater may go (no ads' redirects, app links' web addresses, no pop-ups) and the
  user agent sites play video for.
- `TheaterWeb.kt`: the website viewer's set-up, its WebViewClient and WebChromeClient.
- `PageMeta.kt`: a page's own card (Open Graph title and picture, YouTube ids).
- `Catalog.kt`: a site's catalog (rows of titles), checked the way the PC Theater checks it (`hosts/hearth-theater/src/lib.rs`).
- `CatalogReader.kt`: reads a site's catalog in a hidden web view with the PC Theater's own reader
  (`hosts/hearth-theater/src/reader.js`, copied into the APK when it's built, never copied by hand).
- `TheaterLog.kt`: where these parts log (each app points it at its own log).

Tests: `src/test/java` (Gradle's unit tests, run by android-tv.yml and hearth-truck.yml).
