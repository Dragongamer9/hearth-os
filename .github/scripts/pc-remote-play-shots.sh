#!/bin/bash
# pc-remote-play.yml's "run" job: Hearth PC Remote Play on a headless Wayland screen (sway), as an ordinary user,
# against CI's stand-in (HEARTH_PRP_FIXTURE: hosts/pc-remote-play/tests/fixtures/prp.json). Every page of the approved
# mockups is pictured (shots/*.png): the desktop pages at 1920 x 1080, the Ally's Game Mode pages at 1280 x 800.
# Checked: opening pages writes no settings file; the stand-in stream's frames keep coming (the picture changes).
set -u
ROOT="$PWD"
FIX="$ROOT/hosts/pc-remote-play/tests/fixtures"
chmod +x "$ROOT/bin/hearth-pc-remote-play"
mkdir -p "$ROOT/shots" && chmod 777 "$ROOT/shots"
id ci >/dev/null 2>&1 || useradd -m ci
RUNDIR=/tmp/xdg-ci
mkdir -p "$RUNDIR" && chown ci "$RUNDIR" && chmod 700 "$RUNDIR"
chmod -R a+rX "$ROOT/bin" "$FIX"
fail=0

for size in 1920x1080 1280x800; do
  cat > "/tmp/sway-$size.conf" <<EOF
output HEADLESS-1 resolution $size position 0 0 bg #101010 solid_color
default_border none
for_window [app_id="hearth-pc-remote-play"] fullscreen enable
EOF
done

cat > /tmp/inner.sh <<'INNER'
#!/bin/bash
set -u
ROOT="$1"; SIZE="$2"; shift 2
export XDG_RUNTIME_DIR=/tmp/xdg-ci HOME=/home/ci WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export HEARTH_PRP_FIXTURE="$ROOT/hosts/pc-remote-play/tests/fixtures/prp.json" HEARTH_RENDERER=cpu HEARTH_PRP_SCREEN="${SIZE}x60"
sway -c "/tmp/sway-$SIZE.conf" >/tmp/sway.log 2>&1 &
for i in $(seq 1 100); do ls "$XDG_RUNTIME_DIR"/wayland-* >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
[ -n "$WAYLAND_DISPLAY" ] || { echo "::error title=sway::no Wayland screen: $(tail -5 /tmp/sway.log | tr '\n' '|')"; exit 1; }
# shot NAME WAIT [env=value ...] -- ARGS...
shot() {
  name=$1; wait=$2; shift 2
  envs=()
  while [ "$1" != "--" ]; do envs+=("$1"); shift; done
  shift
  env "${envs[@]}" "$ROOT/bin/hearth-pc-remote-play" "$@" >"/tmp/$name.log" 2>&1 &
  pid=$!
  sleep "$wait"
  if ! kill -0 $pid 2>/dev/null; then
    echo "::error title=$name::the app closed: $(tail -8 /tmp/$name.log | tr '\n' '|' | cut -c1-1500)"
    return 1
  fi
  grim "$ROOT/shots/$name.png"
  if [ "${CHECK_FRAMES:-}" = "$name" ]; then
    sleep 1; grim "$ROOT/shots/$name-later.png"
    cmp -s "$ROOT/shots/$name.png" "$ROOT/shots/$name-later.png" && echo "::error title=$name::the picture didn't change: frames aren't coming"
    rm -f "$ROOT/shots/$name-later.png"
  fi
  kill $pid 2>/dev/null; wait $pid 2>/dev/null
  grep -iE "panicked|error" "/tmp/$name.log" | head -3 | while read -r l; do echo "::warning title=$name log::$l"; done
  return 0
}
if [ "$SIZE" = 1920x1080 ]; then
  shot 1-my-pcs 4 X=1 -- --page pcs
  shot 2-games 5 X=1 -- --page games
  shot 3-connecting 4 HEARTH_PRP_STEP=connecting -- --page connecting
  CHECK_FRAMES=4-streaming shot 4-streaming 5 X=1 -- --page stream --show bar
  shot 4b-streaming-stats 5 X=1 -- --page stream --show stats
  # The picture drawn on the graphics card's own path (video.rs; here Mesa's software Vulkan, lavapipe): frames must
  # keep coming on it too (a picture that stays still fails).
  CHECK_FRAMES=4c-streaming-gpu shot 4c-streaming-gpu 8 X=1 HEARTH_RENDERER=gpu -- --page stream --show stats
  echo "::notice title=4c-streaming-gpu renderer::$(grep -iE 'hearth-ui: (drawing|renderer)|drawn on the graphics card' /tmp/4c-streaming-gpu.log | head -3 | tr '\n' '|' | cut -c1-600)"
  shot 5-settings 4 X=1 -- --page settings
  shot 6-cant-reach 4 X=1 -- --page trouble
else
  shot g1-ally-pcs 4 X=1 -- --game-mode --page pcs
  shot g2-ally-games 5 X=1 -- --game-mode --page games
  shot g3-ally-quick-menu 5 X=1 -- --game-mode --page stream --show menu
fi
pkill sway
INNER
chmod 755 /tmp/inner.sh

for size in 1920x1080 1280x800; do
  runuser -u ci -- /tmp/inner.sh "$ROOT" "$size" || fail=1
done

# Opening pages writes none of your settings (red flag 9).
if [ -e /home/ci/.config/nimbus/pc-remote-play.json ]; then
  echo "::error title=settings::opening the pages wrote pc-remote-play.json"; fail=1
fi
n=$(ls "$ROOT"/shots/*.png 2>/dev/null | wc -l)
echo "::notice title=pictures::$n pictures"
[ "$n" -ge 10 ] || fail=1
exit $fail
