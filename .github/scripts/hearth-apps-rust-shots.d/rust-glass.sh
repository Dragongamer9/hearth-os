# Liquid Glass inside the apps (hearth_ui::glass, adapted from rust-glass; the owner, Dec 18, 2026): Settings, the
# Hearth Store, Files and Resource Monitor with Glass on, before (rg-*-before: today's glass, HEARTH_GLASS_QUALITY=off)
# and after (rg-*-after: the new glass on the graphics card, here Mesa's software Vulkan, so the full look is asked for
# with HEARTH_GLASS_QUALITY=full; rg-*-light is what a weak graphics card gets). Close-ups held at a moment of their
# motion (HEARTH_GLASS_POSE): the tab bar's blob halfway to the next tab, the slider's lens, and the + splitting into
# drops (a strip of five moments). Then the checks: Glass off and drawing with the CPU (no wgpu) look exactly like
# today, and the new glass uses no CPU at rest. A throwaway desktop.json and home; nothing of the person's is read.
RG=/tmp/rust-glass
rm -rf "$RG"; mkdir -p "$RG/files/Documents" "$RG/files/Pictures" "$RG/files/Music" "$RG/files/Projects"
for f in notes.txt report.pdf photo.jpg budget.ods; do : > "$RG/files/$f"; done
RG_OLD_DESK=${HEARTH_DESKTOP_JSON-}
RG_OLD_JOBS=${HEARTH_JOB_FIXTURES-}
# Settings' Glass page asks hearth-your-desktop about Firebox: a steady answer (on, running), so pictures can be compared
mkdir -p "$RG/jobs"
cat > "$RG/jobs/hearth-your-desktop-status.json" <<'JSON'
{"wm": "labwc", "wmNow": "firebox", "firebox": true, "fireboxPref": "default", "fireboxHere": true, "fireboxFails": 0,
 "fireboxPaused": false, "fireboxFallback": null, "fireboxLight": {"light": false, "why": ""}, "notices": [], "notice": null}
JSON
export HEARTH_JOB_FIXTURES="$RG/jobs"
export HEARTH_DESKTOP_JSON="$RG/desktop.json"
rg_look() { # mode material [extra json]
  printf '{"look": "hearth", "mode": "%s", "glassMaterial": "%s", "glassBlur": 35, "glassClear": 55%s}\n' "$1" "$2" "${3:-}" > "$HEARTH_DESKTOP_JSON"
}
# the Store's pretend world (as store-glass.sh)
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=rust glass::the Store's fixture couldn't be made"
rm -rf "$RG/store-home"; cp -a "$SF/home-a" "$RG/store-home" 2>/dev/null || mkdir -p "$RG/store-home"
STORE_ENV="HOME=$RG/store-home XDG_DATA_HOME=$RG/store-home/data XDG_CONFIG_HOME=$RG/store-home/config XDG_CACHE_HOME=$RG/store-home/cache HEARTH_STORE_FIXTURE=$SF HEARTH_STORE_CATALOG=$SF/catalog.json"
RFX="$ROOT/.github/scripts/hearth-apps-rust-shots.d/resmon-fixture.py"
RES_ENV="HEARTH_RESMON_HELPER=$RFX HEARTH_RESMON_PC_FIXTURE=$ROOT/hosts/linux/test/fixtures/resmon/atx-desktop.json"

rg_apps() { # tag quality
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=$2 run "rg-settings-$1" hearth-settings 0 "$BIN/hearth-settings-app" --page glass
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=$2 run "rg-store-$1" hearth-store 0 env $STORE_ENV "$BIN/hearth-store-app"
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=$2 run "rg-files-$1" hearth-files 0 "$BIN/hearth-files-app" "$RG/files" --view large
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=$2 run "rg-resmon-$1" hearth-resmon 0 env $RES_ENV "$BIN/hearth-resmon-app" --page overview
}
rg_look dark on
rg_apps before off
rg_apps after full
rg_apps light light
rg_look light on
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=off run rg-settings-lightmode-before hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run rg-settings-lightmode-after hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run rg-store-lightmode-after hearth-store 0 env $STORE_ENV "$BIN/hearth-store-app"
rg_look dark on
# 150 %: as sharp as at 100 %, nothing bigger than the screen
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run rg-settings-after-150 hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run rg-resmon-after-150 hearth-resmon 0 env $RES_ENV "$BIN/hearth-resmon-app" --page overview
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.3

# Close-ups, held at one moment of their motion
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full HEARTH_GLASS_POSE=0.5 run rg-pose-tabs-blob hearth-resmon 0 env $RES_ENV "$BIN/hearth-resmon-app" --page overview
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full HEARTH_GLASS_POSE=0.5 run rg-pose-store-choices hearth-store 0 env $STORE_ENV "$BIN/hearth-store-app" --page updates
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full HEARTH_GLASS_POSE=1 run rg-pose-slider-lens hearth-settings 0 "$BIN/hearth-settings-app" --page glass
for t in 0 0.25 0.5 0.75 1; do
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full HEARTH_GLASS_POSE=$t run "rg-pose-drops-$t" hearth-files 0 "$BIN/hearth-files-app" "$RG/files" --view large
done

# No CPU at rest with the new glass (gpu-*: the wgpu rule, at most 0.3 % of a core)
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run gpu-rg-settings-glass-rest hearth-settings 10 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=full run gpu-rg-store-choices-rest hearth-store 10 env $STORE_ENV "$BIN/hearth-store-app" --page updates
# Resource Monitor is live (it draws its readings every second), so on CI's software Vulkan each of its redraws costs
# CPU whatever the glass: compared with the glass off, the glass may add little (its blob tabs, glass buttons).
rg_cpu() { # quality: prints the CPU % of a core over 10 s, at rest after 5 s
  HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=$1 env $RES_ENV "$BIN/hearth-resmon-app" --page overview >/tmp/rg-cpu-$1.log 2>&1 &
  local pid=$! a b
  sleep 5.5; a=$(ticks $pid); sleep 10; b=$(ticks $pid)
  kill $pid 2>/dev/null; wait $pid 2>/dev/null
  python3 -c "print('%.2f' % (100.0 * ($b - $a) / $(getconf CLK_TCK) / 10))"
}
rg_off=$(rg_cpu off); rg_full=$(rg_cpu full); rg_light=$(rg_cpu light)
echo "::notice title=rust glass::Resource Monitor (live) on CI's software Vulkan, CPU at rest: glass off ${rg_off}%, full ${rg_full}%, light ${rg_light}%"
python3 -c 'import sys; o, f = float(sys.argv[1]), float(sys.argv[2]); sys.exit(0 if f <= o * 1.5 + 2 else 1)' "$rg_off" "$rg_light" || echo "::error title=rust glass::the light glass makes Resource Monitor's live redraws much heavier (off ${rg_off}%, light ${rg_light}%)"

# Glass off looks exactly like today; with the CPU (tiny-skia, no wgpu) the glass is today's; Solid glass on battery
# and Reduce see-through are today's solid glass. Each pair must be the same picture.
rg_look dark off
HEARTH_RENDERER=gpu run rg-check-off hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=off run rg-check-off-today hearth-settings 0 "$BIN/hearth-settings-app" --page glass
rg_look dark on
HEARTH_RENDERER=cpu run rg-check-cpu hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=cpu HEARTH_GLASS_QUALITY=off run rg-check-cpu-today hearth-settings 0 "$BIN/hearth-settings-app" --page glass
rg_look dark on ', "reduceSeeThrough": true'
HEARTH_RENDERER=gpu run rg-check-reduce hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=off run rg-check-reduce-today hearth-settings 0 "$BIN/hearth-settings-app" --page glass
mkdir -p "$RG/power/BAT0"; printf 'Battery\n' > "$RG/power/BAT0/type"; printf 'System\n' > "$RG/power/BAT0/scope"; printf 'Discharging\n' > "$RG/power/BAT0/status"
rg_look dark on ', "glassBattery": true'
HEARTH_POWER_SUPPLY="$RG/power" HEARTH_RENDERER=gpu run rg-check-battery hearth-settings 0 "$BIN/hearth-settings-app" --page glass
HEARTH_POWER_SUPPLY="$RG/power" HEARTH_RENDERER=gpu HEARTH_GLASS_QUALITY=off run rg-check-battery-today hearth-settings 0 "$BIN/hearth-settings-app" --page glass
python3 - "$ROOT/shots" <<'PY'
import sys
from PIL import Image, ImageChops
d = sys.argv[1]
for a, b, what in [("rg-check-off", "rg-check-off-today", "Glass off"), ("rg-check-cpu", "rg-check-cpu-today", "drawn with the CPU (no wgpu)"),
                   ("rg-check-reduce", "rg-check-reduce-today", "Reduce see-through"), ("rg-check-battery", "rg-check-battery-today", "Solid glass on battery, on battery")]:
    try:
        x, y = Image.open("%s/%s.png" % (d, a)).convert("RGB"), Image.open("%s/%s.png" % (d, b)).convert("RGB")
    except Exception as e:
        print("::error title=rust glass::%s: no picture (%s)" % (what, e)); continue
    box = ImageChops.difference(x, y).getbbox() if x.size == y.size else (0, 0) + x.size
    if box:
        print("::error title=rust glass::%s doesn't look like today: the pictures differ in %s" % (what, box))
    else:
        print("::notice title=rust glass::%s looks exactly like today" % what)
PY
# the light path and the full one differ (dispersion and the tinted shadow are left out on weak graphics cards)
python3 -c '
import sys
from PIL import Image, ImageChops
a, b = Image.open(sys.argv[1]).convert("RGB"), Image.open(sys.argv[2]).convert("RGB")
print("::notice title=rust glass::the light path differs from the full one in %s" % (ImageChops.difference(a, b).getbbox(),))
' "$ROOT/shots/rg-settings-after.png" "$ROOT/shots/rg-settings-light.png" 2>/dev/null || true
grep -h "Liquid Glass" /tmp/rg-settings-after.log /tmp/rg-settings-light.log 2>/dev/null | sort -u | head -3 | while read -r l; do echo "::notice title=rust glass::$l"; done
grep -h "Custom shader primitive is not supported" /tmp/rg-check-cpu.log >/dev/null 2>&1 && echo "::error title=rust glass::the CPU renderer was handed the glass shader"
# the checks' pictures were only for comparing
rm -f "$ROOT"/shots/rg-check-*.png
if [ -n "$RG_OLD_DESK" ]; then export HEARTH_DESKTOP_JSON="$RG_OLD_DESK"; else unset HEARTH_DESKTOP_JSON; fi
if [ -n "$RG_OLD_JOBS" ]; then export HEARTH_JOB_FIXTURES="$RG_OLD_JOBS"; else unset HEARTH_JOB_FIXTURES; fi
unset RG_OLD_DESK RG_OLD_JOBS STORE_ENV RES_ENV
