# The open-source apps for the Hearth Store (docs/mockups/open-source-apps; checklists
# docs/mockups/checklists/open-source-NN-*.md): Hearth Game Fixer (Lutris), each picture next to its board. Each app on a
# pretend world of its own (oss-a-fixture.py: a home folder with what the project keeps there, and stand-ins for its
# commands on PATH), so it shows the board through its real code. Then the app in Edit layout (its parts outlined,
# its own blocks window) and a part's Customize. Sourced by hearth-apps-rust-test.sh inside its headless screen; run() is its.
OA=/tmp/oss-a
rm -rf "$OA"; mkdir -p "$OA"
oss_world() { # APP: its home and stand-ins
  OB=$(python3 "$ROOT/.github/scripts/hearth-apps-rust-shots.d/oss-a-fixture.py" "$OA" "$1" | tail -1) || echo "::error title=oss-a fixture::$1's world couldn't be made"
  OH="$OA/$1/home"
}
oss() { # NAME APP_ID COMMAND…: pictured in that world, Hearth's own dark look
  local n=$1 id=$2
  shift 2
  run "$n" "$id" 0 env HOME="$OH" XDG_CONFIG_HOME="$OH/.config" XDG_DATA_HOME="$OH/.local/share" HEARTH_DESKTOP_JSON="$OH/.local/share/nimbus/desktop.json" PATH="$OB:$PATH" "$@"
}

# ---- 01 Hearth Game Fixer (Lutris)
oss_world game-fixer
GF="$BIN/hearth-game-fixer"
oss oss-a-01-game-fixer hearth-game-fixer "$GF" --game bfme2
oss oss-a-01-game-fixer-install hearth-game-fixer "$GF" --game bfme2 --show install
oss oss-a-01-game-fixer-exigo hearth-game-fixer "$GF" --game exigo
# its controller view (board controller-views/09-game-fixer): Games, Fixes, Logs, Settings, then Games at a
# handheld's 1920x1080 at 150 % (1280 x 720 for the app)
oss oss-a-01-game-fixer-tv-1-games hearth-game-fixer "$GF" --controller --game bfme2
oss oss-a-01-game-fixer-tv-2-fixes hearth-game-fixer "$GF" --controller --game bfme2 --tv-page fixes
oss oss-a-01-game-fixer-tv-3-logs hearth-game-fixer "$GF" --controller --game bfme2 --tv-page logs
oss oss-a-01-game-fixer-tv-4-settings hearth-game-fixer "$GF" --controller --game bfme2 --tv-page settings
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
oss oss-a-01-game-fixer-tv-5-handheld hearth-game-fixer "$GF" --controller --game bfme2
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4.5 oss oss-a-01-game-fixer-editing hearth-game-fixer env HEARTH_ARRANGE_OPEN=game-fixer:window HEARTH_STUDIO_STAGE=game-fixer:none "$GF" --game bfme2
SHOT_WAIT=4.5 oss oss-a-01-game-fixer-customize hearth-game-fixer env HEARTH_ARRANGE_OPEN=game-fixer:game HEARTH_STUDIO_STAGE=game-fixer:customize "$GF" --game bfme2
# Opening it wrote nothing of Lutris' (red flag 9: only what you change is written)
if [ -n "$(find "$OH/.config/lutris" -newer "$OA/game-fixer/lutris-games.json" -type f 2>/dev/null)" ]; then
  echo "::error title=oss-01 game fixer::opening it changed a Lutris settings file"
fi

# ---- 02 Proton Manager (ProtonUp-Qt): Settings › Gaming › Proton and Wine
oss_world proton-manager
PM="$BIN/hearth-proton-manager"
export HEARTH_BUILTIN_PROTON_DIR="$OA/proton-manager/builtin" HEARTH_PM_WHO=Dragongamer9 HEARTH_PM_PC="Nvidia PC"
before=$(md5sum "$OH/.local/share/Steam/config/config.vdf")
SHOT_WAIT=4 oss oss-a-02-proton-manager hearth-proton-manager "$PM"
SHOT_WAIT=4.5 oss oss-a-02-proton-manager-editing hearth-proton-manager env HEARTH_ARRANGE_OPEN=proton-manager:page HEARTH_STUDIO_STAGE=proton-manager:none "$PM"
# its controller view (board controller-views/08-proton-manager): On this device, Get more, Per game, then On this
# device at a handheld's 1920x1080 at 150 % (1280 x 720 for the app)
SHOT_WAIT=4 oss oss-a-02-proton-manager-tv-1-device hearth-proton-manager "$PM" --controller
SHOT_WAIT=4 oss oss-a-02-proton-manager-tv-2-get hearth-proton-manager "$PM" --controller --tv-page get
SHOT_WAIT=4 oss oss-a-02-proton-manager-tv-3-games hearth-proton-manager "$PM" --controller --tv-page games
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4 oss oss-a-02-proton-manager-tv-4-handheld hearth-proton-manager "$PM" --controller
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
[ "$before" = "$(md5sum "$OH/.local/share/Steam/config/config.vdf")" ] || echo "::error title=oss-02 proton manager::opening it changed Steam's config.vdf"
unset HEARTH_BUILTIN_PROTON_DIR HEARTH_PM_WHO HEARTH_PM_PC

# ---- 03 Hearth Overlay (MangoHud + GOverlay): its settings beside a game with MangoHud drawing over it (vkcube on
# CI's software Vulkan stands in for the game, when MangoHud and vkcube are here)
oss_world overlay
OV="$BIN/hearth-overlay"
vk=
if command -v vkcube >/dev/null 2>&1; then
  env HOME="$OH" XDG_CONFIG_HOME="$OH/.config" MANGOHUD=1 MANGOHUD_CONFIGFILE="$OH/.config/MangoHud/MangoHud.conf" vkcube --wsi wayland >/tmp/vkcube.log 2>&1 &
  vk=$!
  sleep 2
  kill -0 "$vk" 2>/dev/null || { echo "::notice title=oss-03 overlay::no game stand-in: $(tail -c 400 /tmp/vkcube.log | tr '\n' '|')"; vk=; }
else
  echo "::notice title=oss-03 overlay::vkcube isn't here, so the picture has no game under MangoHud"
fi
swaymsg 'for_window [app_id="hearth-overlay"] floating enable, resize set 660 770, move position 610 15' >/dev/null 2>&1
before=$(md5sum "$OH/.config/MangoHud/MangoHud.conf")
SHOT_WAIT=3.5 oss oss-a-03-overlay hearth-overlay "$OV"
SHOT_WAIT=3.5 oss oss-a-03-overlay-forza hearth-overlay "$OV" --game wine-ForzaHorizon5.conf
# its controller view (board controller-views/23-overlay): What shows, Where, Look, Limit, Keys, then What shows at a
# handheld's 1920x1080 at 150 % (1280 x 720 for the app)
# the controller view fills the screen like the other apps' (the floating window above was for the picture over a game)
swaymsg 'for_window [app_id="hearth-overlay"] floating disable' >/dev/null 2>&1
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-1-what-shows hearth-overlay "$OV" --controller
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-2-where hearth-overlay "$OV" --controller --tv-page where
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-3-look hearth-overlay "$OV" --controller --tv-page look
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-4-limit hearth-overlay "$OV" --controller --tv-page limit
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-5-keys hearth-overlay "$OV" --controller --tv-page keys
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
SHOT_WAIT=3.5 oss oss-a-03-overlay-tv-6-handheld hearth-overlay "$OV" --controller
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4.5 oss oss-a-03-overlay-editing hearth-overlay env HEARTH_ARRANGE_OPEN=overlay:settings HEARTH_STUDIO_STAGE=overlay:none "$OV"
[ "$before" = "$(md5sum "$OH/.config/MangoHud/MangoHud.conf")" ] || echo "::error title=oss-03 overlay::opening it changed MangoHud.conf"
# Drag it in the game to place it anywhere (place.rs): Hearth's see-through window over the game with the overlay's
# ghost, dragged from near the top left to the middle (wl-drag.py); MangoHud's file gets the spot as it moves.
( sleep 2.2; python3 "$ROOT/.github/scripts/wl-drag.py" 1280 800 90,80 520,330 --steps 30 >/tmp/ov-drag.log 2>&1 ) &
SHOT_WAIT=4.5 oss oss-a-03-overlay-place hearth-overlay-place "$OV" --place --at 40,40
ox=$(grep -E '^offset_x=' "$OH/.config/MangoHud/MangoHud.conf" | tail -1 | cut -d= -f2)
oy=$(grep -E '^offset_y=' "$OH/.config/MangoHud/MangoHud.conf" | tail -1 | cut -d= -f2)
if [ "${ox:-0}" -gt 300 ] && [ "${oy:-0}" -gt 150 ]; then echo "::notice title=oss-03 overlay place::dragged: MangoHud's position top-left, offset $ox, $oy ($(cat /tmp/ov-drag.log))"
else echo "::error title=oss-03 overlay place::the drag didn't place it (offset ${ox:-none}, ${oy:-none}; $(cat /tmp/ov-drag.log))"; fi
# Warn when hot (hot.rs): Hearth's watch reads the card's temperature (86 °C here, a stand-in file) and MangoHud shows
# its warning line in the game through its exec= line.
echo 86000 > /tmp/ov-temp
printf 'exec=cat %s/hearth-overlay-hot\n' "$XDG_RUNTIME_DIR" >> "$OH/.config/MangoHud/MangoHud.conf"
env HOME="$OH" XDG_CONFIG_HOME="$OH/.config" HEARTH_OVERLAY_TEMP=/tmp/ov-temp "$OV" --watch >/tmp/ov-watch.log 2>&1 &
ow=$!
sleep 2.5
grep -q 'hot' "$XDG_RUNTIME_DIR/hearth-overlay-hot" 2>/dev/null && echo "::notice title=oss-03 overlay hot::$(cat "$XDG_RUNTIME_DIR/hearth-overlay-hot")" || echo "::error title=oss-03 overlay hot::no warning written ($(tail -c 300 /tmp/ov-watch.log))"
SHOT_WAIT=3.5 oss oss-a-03-overlay-hot hearth-overlay "$OV"
echo 70000 > /tmp/ov-temp; sleep 2.5
[ -s "$XDG_RUNTIME_DIR/hearth-overlay-hot" ] && [ -n "$(tr -d '[:space:]' < "$XDG_RUNTIME_DIR/hearth-overlay-hot")" ] && echo "::error title=oss-03 overlay hot::the warning stayed after it cooled"
kill $ow 2>/dev/null; wait $ow 2>/dev/null
[ -n "$vk" ] && { kill "$vk" 2>/dev/null; wait "$vk" 2>/dev/null; }

# ---- 08 Hearth Bottles (Bottles): two programs running in Office and tools (stand-ins with its WINEPREFIX)
oss_world bottles
BO="$BIN/hearth-bottles"
sh "$OA/bottles/run-office.sh"
sleep 1.5
SHOT_WAIT=4 oss oss-a-08-bottles hearth-bottles "$BO" --bottle "Office and tools"
SHOT_WAIT=4.5 oss oss-a-08-bottles-editing hearth-bottles env HEARTH_ARRANGE_OPEN=bottles:bottle HEARTH_STUDIO_STAGE=bottles:none "$BO" --bottle "Office and tools"
# its controller view (board controller-views/07-bottles): Bottles, Running, Get a program, Settings, then Bottles at a
# handheld's 1920x1080 at 150 % (1280 x 720 for the app)
SHOT_WAIT=4 oss oss-a-08-bottles-tv-1-bottles hearth-bottles "$BO" --controller --bottle "Office and tools"
SHOT_WAIT=4 oss oss-a-08-bottles-tv-2-running hearth-bottles "$BO" --controller --bottle "Office and tools" --tv-page running
SHOT_WAIT=4 oss oss-a-08-bottles-tv-3-get hearth-bottles "$BO" --controller --bottle "Office and tools" --tv-page get
SHOT_WAIT=4 oss oss-a-08-bottles-tv-4-settings hearth-bottles "$BO" --controller --bottle "Office and tools" --tv-page settings
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4 oss oss-a-08-bottles-tv-5-handheld-bottles hearth-bottles "$BO" --controller --bottle "Office and tools"
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
pkill -f "import time; x = bytearray" 2>/dev/null
# A community installer run by Hearth step by step (installer.rs): Notepad++'s manifest from bottlesdevs/programs
# (a stand-in answer), its extras with winetricks, the download checked, the setup run with the bottle's Wine, the
# registry, the installer's own script skipped, and Notepad++ added to the bottle's programs.
SHOT_WAIT=3 oss oss-a-08-bottles-installing hearth-bottles "$BO" --bottle "Trying something" --install notepad-plus-plus
SHOT_WAIT=15 oss oss-a-08-bottles-installed hearth-bottles "$BO" --bottle "Trying something" --install notepad-plus-plus
grep -q 'name: Notepad++' "$OH/.local/share/hearth/bottles/trying/bottle.yml" && echo "::notice title=oss-08 installer::Notepad++ is in the bottle's programs; $(tr '\n' '|' < "$OA/bottles/wine.log" | cut -c1-600)" || echo "::error title=oss-08 installer::the program wasn't added ($(tr '\n' '|' < "$OA/bottles/wine.log" 2>/dev/null | cut -c1-400))"

# ---- 17 Hearth 3D (Blender): the quad mech (Blender's answer stands in: oss-a-fixture.py's scene)
oss_world hearth-3d
H3="$BIN/hearth-3d"
SHOT_WAIT=4 oss oss-a-17-hearth-3d hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body
SHOT_WAIT=4 oss oss-a-17-hearth-3d-wire hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Gun --shade wire
# its controller view (board controller-views/15-hearth-3d): Model, Scene, Materials, Render, then Model at a
# handheld's 1920x1080 at 150 % (1280 x 720 for the app)
SHOT_WAIT=4 oss oss-a-17-hearth-3d-tv-1-model hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --controller
SHOT_WAIT=4 oss oss-a-17-hearth-3d-tv-2-scene hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --controller --tv-page scene
SHOT_WAIT=4 oss oss-a-17-hearth-3d-tv-3-materials hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --controller --tv-page materials
SHOT_WAIT=4 oss oss-a-17-hearth-3d-tv-4-render hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --controller --tv-page render
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4 oss oss-a-17-hearth-3d-tv-5-handheld hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --controller
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 1
SHOT_WAIT=4.5 oss oss-a-17-hearth-3d-editing hearth-3d env HEARTH_ARRANGE_OPEN=hearth-3d:studio HEARTH_STUDIO_STAGE=hearth-3d:none "$H3" "$OH/Models/quad-mech.blend" --pick Body
# Hearth 3D's Box select, Tab, Sculpt and Paint, each driven by a real drag (wl-drag.py, wlroots' virtual pointer):
# a drawn box picks the objects in it; Tab with a box drawn over part of Body's own mesh (Blender's stand-in gives it:
# a box of quads) picks those points; a Sculpt stroke (Draw) raises the mesh under it; a Paint stroke paints it.
DRAG="python3 $ROOT/.github/scripts/wl-drag.py 1280 800"
( sleep 3; $DRAG 250,160 760,470 --steps 25 >/tmp/h3d-drag.log 2>&1 ) &
SHOT_WAIT=5 oss oss-a-17-hearth-3d-box hearth-3d "$H3" "$OH/Models/quad-mech.blend" --tool box
( sleep 3.5; $DRAG 420,220 560,330 --steps 20 >>/tmp/h3d-drag.log 2>&1 ) &
SHOT_WAIT=5.5 oss oss-a-17-hearth-3d-edit hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --mode edit
( sleep 3.5; $DRAG 400,300 470,280 540,300 610,290 680,310 --steps 12 >>/tmp/h3d-drag.log 2>&1 ) &
SHOT_WAIT=6 oss oss-a-17-hearth-3d-sculpt hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --mode sculpt
( sleep 3.5; $DRAG 400,300 470,280 540,300 610,290 680,310 --steps 12 >>/tmp/h3d-drag.log 2>&1 ) &
SHOT_WAIT=6 oss oss-a-17-hearth-3d-paint hearth-3d "$H3" "$OH/Models/quad-mech.blend" --pick Body --mode paint
echo "::notice title=oss-17 drags::$(tr '\n' ' ' < /tmp/h3d-drag.log)"
