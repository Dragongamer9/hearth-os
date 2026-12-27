# The Hearth Store as the only store on the PC (mockups docs/mockups/hearth-store-one-store/store-1..9, checklist
# docs/mockups/checklists/hearth-store-one-store.md): Flathub's and AppImageHub's answers from a pretend world (no
# network), Flatpaks installed with updates waiting, an AppImage from here with a newer one out.
# store.sh's pretend world and helpers when it hasn't run yet (this file sorts before it, or runs alone with "only")
if ! type store_home >/dev/null 2>&1; then
  SF=/tmp/store-fixture
  rm -rf "$SF"
  python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
  STORE_LOOK="$HOME/.local/share/nimbus/desktop.json"
  store_home() { # NAME [WORLD]
    export HOME_BEFORE_STORE="${HOME_BEFORE_STORE:-$HOME}"
    export HOME="$SF/$1" XDG_DATA_HOME="$SF/$1/data" XDG_CONFIG_HOME="$SF/$1/config" XDG_CACHE_HOME="$SF/$1/cache"
    export HEARTH_DESKTOP_JSON="$STORE_LOOK" HEARTH_STORE_FIXTURE="$SF/${2:-.}" HEARTH_STORE_CATALOG="$SF/catalog.json"
  }
  store_done() {
    export HOME="$HOME_BEFORE_STORE"
    unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME HEARTH_DESKTOP_JSON HEARTH_STORE_FIXTURE HEARTH_STORE_CATALOG HOME_BEFORE_STORE
  }
fi
OW="$SF/one-world"
mkdir -p "$OW"
for f in releases.json fuse this-pc.json; do [ -e "$SF/$f" ] && cp -a "$SF/$f" "$OW/"; done
python3 - "$OW" "$SF/home-a" <<'PY'
import json, os, sys
w, home = sys.argv[1], sys.argv[2]
def hit(i, n, s, dev, v, inst, cats, lic="GPL-3.0"):
    return {"app_id": i, "name": n, "summary": s, "icon": "https://icons.invalid/%s.png" % i, "developer_name": dev,
            "verification_verified": v, "installs_last_month": inst, "project_license": lic, "is_free_license": True, "main_categories": cats}
games = [
    hit("org.prismlauncher.PrismLauncher", "Prism Launcher", "Every Minecraft version, mod pack and account in one place", "Prism Launcher team", True, 900000, "Game"),
    hit("com.heroicgameslauncher.hgl", "Heroic Games Launcher", "Epic, GOG and Amazon", "the Heroic team", True, 1200000, "Game"),
    hit("net.lutris.Lutris", "Lutris", "Every launcher in one", "Lutris", True, 800000, "Game"),
    hit("org.libretro.RetroArch", "RetroArch", "Every classic console", "Libretro", True, 700000, "Game"),
    hit("com.usebottles.bottles", "Bottles", "Windows apps and games", "Bottles Developers", True, 650000, "Game"),
    hit("org.DolphinEmu.dolphin-emu", "Dolphin", "GameCube and Wii", "Dolphin Team", True, 500000, "Game"),
    hit("org.ppsspp.PPSSPP", "PPSSPP", "PSP games", "Henrik Rydgård", True, 400000, "Game"),
    hit("net.davidotek.pupgui2", "ProtonUp-Qt", "Proton and Wine versions", "DavidoTek", True, 380000, "Game"),
    hit("net.supertuxkart.SuperTuxKart", "SuperTuxKart", "Kart racing with friends", "SuperTuxKart Team", True, 300000, "Game"),
    hit("org.luanti.luanti", "Luanti", "Build open voxel worlds", "Luanti", True, 250000, "Game"),
    hit("com.steamgriddb.steam-rom-manager", "Steam ROM Manager", "Put emulators in Steam", "SteamGridDB", False, 200000, "Game"),
]
popular = [games[1], hit("com.obsproject.Studio", "OBS Studio", "Record and stream", "OBS Project", True, 2000000, "AudioVideo"),
           hit("org.blender.Blender", "Blender", "3D modelling and animation", "Blender Foundation", True, 1500000, "Graphics")] + games[2:]
json.dump({"hits": popular}, open(os.path.join(w, "flathub-collection-popular-page-1-per_page-48.json"), "w"))
json.dump({"hits": games}, open(os.path.join(w, "flathub-collection-category-Game-page-1-per_page-48.json"), "w"))
# the other categories (their counts on the pills)
for cat, n in (("Graphics", 3), ("Office", 2), ("Network", 4), ("AudioVideo", 5), ("Education", 2), ("Science", 1), ("Development", 6), ("Utility", 4), ("System", 3)):
    json.dump({"hits": [hit("org.example.%s%d" % (cat, i), "%s app %d" % (cat, i), "An app", "Someone", i % 2 == 0, 1000 * (10 - i), cat) for i in range(n)]},
              open(os.path.join(w, "flathub-collection-category-%s-page-1-per_page-48.json" % cat), "w"))
json.dump({"hits": [games[1], hit("com.heroicgameslauncher.hgl.Extra", "Heroic Extras", "Themes for Heroic", "someone", False, 900, "Game")]}, open(os.path.join(w, "flathub-search.json"), "w"))
json.dump({"description": "<p>Play your Epic, GOG and Amazon Prime games. Heroic installs and updates them, runs them with Proton or Wine, syncs your cloud saves, and can add them to Steam so they show up in Game Mode.</p>",
           "screenshots": [], "releases": [{"version": "2.15.2", "timestamp": "1764600000"}], "urls": {"homepage": "https://heroicgameslauncher.com"}},
          open(os.path.join(w, "flathub-appstream-com.heroicgameslauncher.hgl.json"), "w"))
open(os.path.join(w, "flatpak-metadata-com.heroicgameslauncher.hgl.txt"), "w").write(
    "[Application]\nname=com.heroicgameslauncher.hgl\n\n[Context]\nshared=network;ipc;\nsockets=x11;pulseaudio;\ndevices=all;\nfilesystems=xdg-download;~/Games;\n")
open(os.path.join(w, "flatpak-list.txt"), "w").write(
    "net.lutris.Lutris\tLutris\t0.5.18\tflathub\tuser\t120.4 MB\ncom.usebottles.bottles\tBottles\t51.15\tflathub\tsystem\t88.0 MB\n"
    "org.libretro.RetroArch\tRetroArch\t1.19.1\tflathub\tuser\t310.2 MB\ncom.obsproject.Studio\tOBS Studio\t31.0.2\tflathub\tsystem\t420.5 MB\n")
open(os.path.join(w, "flatpak-updates.txt"), "w").write(
    "org.libretro.RetroArch\t1.20.0\t64.0 MB\tuser\norg.gnome.Platform\t48\t38.1 MB\tuser\norg.freedesktop.Platform.GL.default\t24.08\t120.0 MB\tuser\n")
feed = {"items": [
    {"name": "Kdenlive", "description": "Edit videos with many tracks", "categories": ["AudioVideo", "Video"], "authors": [{"name": "KDE"}], "license": "GPL-3.0",
     "links": [{"type": "GitHub", "url": "KDE/kdenlive"}], "icons": ["Kdenlive/icons/kdenlive.png"], "screenshots": []},
    {"name": "UltiMaker Cura", "description": "Slice models for your printer", "categories": ["Graphics", "3DGraphics"], "authors": [{"name": "UltiMaker"}], "license": "LGPL-3.0",
     "links": [{"type": "GitHub", "url": "Ultimaker/Cura"}], "icons": [], "screenshots": []},
    {"name": "LM Studio", "description": "Run AI models on this PC", "categories": ["Development"], "authors": [{"name": "Element Labs"}], "license": "",
     "links": [{"type": "Download", "url": "https://lmstudio.ai"}], "icons": [], "screenshots": []},
    {"name": "Heroic Games Launcher", "description": "Epic, GOG and Amazon games", "categories": ["Game"], "authors": [{"name": "Heroic team"}], "license": "GPL-3.0",
     "links": [{"type": "GitHub", "url": "Heroic-Games-Launcher/HeroicGamesLauncher"}], "icons": [], "screenshots": []},
    {"name": "Krita", "description": "Paint and draw", "categories": ["Graphics"], "authors": [{"name": "KDE"}], "license": "GPL-3.0",
     "links": [{"type": "Download", "url": "https://krita.org/en/download/"}], "icons": [], "screenshots": []},
]}
json.dump(feed, open(os.path.join(w, "appimagehub-feed.json"), "w"))
rel = lambda slug, tag, name: json.dump([{"tag_name": tag, "assets": [
    {"name": name, "browser_download_url": "https://github.invalid/" + name, "size": 190000000},
    {"name": "SHA256SUMS", "browser_download_url": "https://github.invalid/SHA256SUMS", "size": 300}]}], open(os.path.join(w, "appimage-releases-%s.json" % slug), "w"))
json.dump([{"tag_name": "v25.04.0-beta1", "prerelease": True, "assets": [{"name": "kdenlive-25.04.0-beta1-x86_64.AppImage", "browser_download_url": "https://github.invalid/b.AppImage", "size": 195000000}]},
           {"tag_name": "v24.12.3", "published_at": "2026-11-28T10:00:00Z", "assets": [
    {"name": "kdenlive-24.12.3-x86_64.AppImage", "browser_download_url": "https://github.invalid/k.AppImage", "size": 190000000},
    {"name": "kdenlive-24.12.3-x86_64.AppImage.zsync", "browser_download_url": "https://github.invalid/k.zsync", "size": 900},
    {"name": "SHA256SUMS", "browser_download_url": "https://github.invalid/SHA256SUMS", "size": 300}]}], open(os.path.join(w, "appimage-releases-kdenlive.json"), "w"))
json.dump({"download_size": 168000000, "installed_size": 520000000}, open(os.path.join(w, "flathub-summary-com.heroicgameslauncher.hgl.json"), "w"))
rel("ultimaker-cura", "5.9.1", "UltiMaker-Cura-5.9.1-linux-X64.AppImage")
rel("heroic-games-launcher", "v2.15.2", "Heroic-2.15.2-linux-x86_64.AppImage")
# an AppImage from here, one version behind
apps = os.path.join(home, ".local/share/applications"); os.makedirs(apps, exist_ok=True)
open(os.path.join(apps, "hearth-appimage-ultimaker-cura.desktop"), "w").write(
    "[Desktop Entry]\nType=Application\nName=UltiMaker Cura\nExec=\"%s/Applications/ultimaker-cura.AppImage\" %%U\nX-Hearth-Store=appimage\nX-Hearth-Store-Version=5.8.0\n" % home)
# its AppImage, really there (a menu entry alone isn't an installed app: appimagehub::installed)
os.makedirs(os.path.join(home, "Applications"), exist_ok=True)
open(os.path.join(home, "Applications", "ultimaker-cura.AppImage"), "w").write("pretend UltiMaker Cura 5.8.0 AppImage\n")
# Kdenlive's menu entry left behind with no AppImage: it must show as Get, never Installed
open(os.path.join(apps, "hearth-appimage-kdenlive.desktop"), "w").write(
    "[Desktop Entry]\nType=Application\nName=Kdenlive\nExec=\"%s/Applications/kdenlive.AppImage\" %%U\nX-Hearth-Store=appimage\nX-Hearth-Store-Version=24.12.3\n" % home)
PY

store_home home-a one-world
run store-one-1-home hearth-store 20 "$BIN/hearth-store-app"
run store-one-2-flatpak hearth-store 3 "$BIN/hearth-store-app" --page flatpak
run store-one-3-flatpak-app hearth-store 3 "$BIN/hearth-store-app" --page flatpak:com.heroicgameslauncher.hgl
run store-one-4-appimage hearth-store 3 "$BIN/hearth-store-app" --page appimage
run store-one-5-appimage-app hearth-store 3 "$BIN/hearth-store-app" --page appimage:kdenlive
run store-one-6-search hearth-store 3 "$BIN/hearth-store-app" --page find:heroic
run store-one-7-library hearth-store 3 "$BIN/hearth-store-app" --page store-library
run store-one-8-settings hearth-store 3 "$BIN/hearth-store-app" --page settings
run store-one-9-controller hearth-store 3 "$BIN/hearth-store-app" --controller --page flatpak --focus fp:com.heroicgameslauncher.hgl
run store-one-10-category hearth-store 3 "$BIN/hearth-store-app" --page flatpak --controller --focus cat:Games
# An AppImage file opened in the Store (the only store on this PC): offered a place in Applications
printf 'AI' > "$SF/home-a/Downloads-test.AppImage" 2>/dev/null || true
run store-one-11-open-file hearth-store 3 "$BIN/hearth-store-app" --open "$SF/home-a/Downloads-test.AppImage"
# Opening it wrote none of your settings (red flag 9)
[ -e "$XDG_CONFIG_HOME/nimbus/hearth-store.json" ] && echo "::error title=store-one::opening the Store wrote hearth-store.json: $(cat "$XDG_CONFIG_HOME/nimbus/hearth-store.json")"
store_done
# flatpak didn't answer (the owner, Dec 10: "IF AN APP ISNT INSTALLED ON THE PC IS SHOULD NOT SHOW ITS INSTALLED"): the
# Store says it can't tell which Flatpaks are here, with Check again, never Installed or Get.
mkdir -p "$OW/no-answer"
find "$OW" -maxdepth 1 -type f -exec cp -a {} "$OW/no-answer/" \;
touch "$OW/no-answer/flatpak-list-fails"
store_home home-a one-world/no-answer
run store-one-12-flatpak-cant-tell hearth-store 3 "$BIN/hearth-store-app" --page flatpak:com.heroicgameslauncher.hgl
run store-one-13-library-cant-tell hearth-store 3 "$BIN/hearth-store-app" --page store-library
store_done
# Two Hearths on this PC (os-bases/scratch/MOVE-FROM-DEBIAN.md): the Flatpaks whose updates wait until one is chosen are said, with where to choose.
mkdir -p "$OW/two-hearths"
find "$OW" -maxdepth 1 -type f -exec cp -a {} "$OW/two-hearths/" \;
echo '{"beside": true, "first": false, "homes": true, "heldApps": ["net.lutris.Lutris", "com.usebottles.bottles", "com.obsproject.Studio"]}' > "$OW/two-hearths/hearth-move-status.json"
store_home home-a one-world/two-hearths
run store-one-14-library-waits hearth-store 3 "$BIN/hearth-store-app" --page store-library
run store-one-15-library-waits-controller hearth-store 3 "$BIN/hearth-store-app" --controller --page store-library --focus held
run store-one-16-app-waits hearth-store 3 "$BIN/hearth-store-app" --page flatpak:net.lutris.Lutris
store_done
