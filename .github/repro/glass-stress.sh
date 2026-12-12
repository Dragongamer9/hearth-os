#!/bin/bash
# Mantel (look $1) on labwc headless, drawn with Qt's OpenGL renderer on Mesa's llvmpipe, under gdb; stressed for a
# few minutes. Fails (exit 1) when Mantel crashes, with its backtrace as a STACK notice. (.github/workflows/mantel-glass-crash.yml)
set -u
look="${1:-glass}"
variant="${2:-as-is}"
# Variants (finding the cause): nolayer = the frost without its round-corner effect; stable = the effect's component
# made once, owned by the frost
case "$variant" in
  nolayer) python3 - <<'PY'
p = 'hosts/linux/desktop/shell/Frost.qml'; s = open(p).read()
s = s.replace('layer.enabled: !!corners && corners.status === Component.Ready', 'layer.enabled: false'); open(p, 'w').write(s)
PY
  ;;
  stable) python3 - <<'PY'
p = 'hosts/linux/desktop/shell/Frost.qml'; s = open(p).read()
s = s.replace('readonly property var corners: gpu ? Qt.createComponent("FrostBlur.qml") : null',
  'property Component corners: null\n    function makeCorners() { if (gpu && !corners) corners = Qt.createComponent("FrostBlur.qml", Component.PreferSynchronous, fr); }\n    onGpuChanged: makeCorners()')
s = s.replace('Component.onCompleted: Qt.callLater(place)', 'Component.onCompleted: { makeCorners(); Qt.callLater(place); }'); open(p, 'w').write(s)
PY
  ;;
  sibling|inset) cp ".github/repro/variants/$variant/Frost.qml" hosts/linux/desktop/shell/Frost.qml ;;
esac
git diff --stat
mkdir -p out
export XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/.config/nimbus" "$HOME/.local/share/nimbus" && chmod 700 "$XDG_RUNTIME_DIR"
printf '{"look": "%s"}\n' "$look" > "$HOME/.local/share/nimbus/desktop.json"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_HEADLESS_OUTPUTS=1
export NIMBUS_SHARE="$PWD/hosts/linux" HEARTH_CHECKS=1
# The graphics-card path: Qt Quick on OpenGL (Mesa's llvmpipe), not the software renderer the picture runs use.
unset QT_QUICK_BACKEND
export QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 QT_QPA_PLATFORM=wayland
chmod +x hosts/linux/desktop/theme/apply.sh
# labwc with Mantel's settings but without its autostart: Mantel runs here, under gdb
cp -r hosts/linux/desktop/labwc /tmp/lw && printf '#!/bin/sh\n' > /tmp/lw/autostart
dbus-daemon --session --fork --address="unix:path=$XDG_RUNTIME_DIR/bus" && export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
labwc -C /tmp/lw > out/labwc.log 2>&1 &
for i in $(seq 1 30); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && break; sleep 1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? 2>/dev/null | head -1)")
wlr-randr --output HEADLESS-1 --custom-mode 1920x1080 || true
SH="$NIMBUS_SHARE/desktop/shell"
export DEBUGINFOD_URLS="https://debuginfod.fedoraproject.org/"
gdb -q -batch -ex 'set debuginfod enabled on' -ex 'set pagination off' -ex 'set width 0' -ex 'set print frame-arguments none' \
  -ex 'handle SIGPIPE SIGUSR1 SIGUSR2 SIG32 SIG33 SIG34 SIG35 nostop noprint pass' \
  -ex run -ex 'echo ===CRASH-BT===\n' -ex 'bt 60' -ex 'echo ===END-BT===\n' -ex 'thread apply all bt 30' --args quickshell -p "$SH" > out/mantel.log 2>&1 &
gdbpid=$!
sleep 40
ipc() { timeout 15 quickshell ipc -p "$SH" call "$@" >/dev/null 2>&1; sleep "${W:-1}"; }
alive() { kill -0 "$gdbpid" 2>/dev/null && ! grep -q "received signal SIG\(SEGV\|ABRT\|BUS\|FPE\|ILL\)" out/mantel.log; }
grep -i "rhi\|opengl\|llvmpipe\|software" out/mantel.log | head -5 | sed 's/^/::notice title=RENDERER::/'
timeout 10 grim out/start.png || true
foot -T Notes sh -c 'sleep 900' >/dev/null 2>&1 &
crashed=""
for round in $(seq 1 12); do
  alive || { crashed="round $round (before its steps)"; break; }
  ipc launcher toggle; ipc launcher toggle
  ipc quick toggle; ipc quick toggle
  ipc calendar toggle; ipc calendar toggle
  ipc settings page appearance; ipc settings close
  ipc menu open; ipc menu close
  case $((round % 4)) in
    1) wlr-randr --output HEADLESS-1 --scale 1.25 ;;
    2) wlr-randr --output HEADLESS-1 --scale 1.5 ;;
    3) wlr-randr --output HEADLESS-1 --scale 2 ;;
    0) wlr-randr --output HEADLESS-1 --scale 1 ;;
  esac
  sleep 3
  alive || { crashed="round $round (after the scale change)"; break; }
  # the lid closing and opening: the screen goes away and comes back (Mantel's windows are made again)
  wlr-randr --output HEADLESS-1 --off; sleep 3; wlr-randr --output HEADLESS-1 --on; sleep 4
  alive || { crashed="round $round (after the screen came back)"; break; }
  foot -T "Window $round" sh -c 'sleep 4' >/dev/null 2>&1 &
  [ "$round" = 1 ] && { timeout 10 grim out/round1.png || true; }
done
sleep 5
alive || [ -n "$crashed" ] || crashed="at the end"
if [ -n "$crashed" ]; then
  echo "::error title=CRASH ($look $variant)::Mantel crashed: $crashed: $(grep -m1 'received signal' out/mantel.log)"
  awk '/===CRASH-BT===/{f=1;next} /===END-BT===/{f=0} f' out/mantel.log | grep -v -E '^Downloading|^\[|^$' | cut -c1-260 > out/stack.txt
  short() { sed -E 's/ \(.*\) at / at /; s/0x[0-9a-f]+ in //; s#/usr/src/debug/[^/]+/##' | cut -c1-170; }
  echo "::notice title=STACK 1 ($look $variant)::$(head -20 out/stack.txt | short | tr '\n' '|')"
  echo "::notice title=STACK 2 ($look $variant)::$(sed -n 21,45p out/stack.txt | short | tr '\n' '|')"
  echo "::notice title=LOG-TAIL ($look $variant)::$(awk '/received signal/{exit} {print}' out/mantel.log | grep -v -E '^\[New Thread|^\[Thread|Qt6CT|FileView' | tail -25 | cut -c1-200 | tr '\n' '|')"
  exit 1
fi
echo "::notice title=OK ($look $variant)::Mantel ran 12 rounds (launcher, Quick Access, calendar, Settings, menu, scale 1-2, screen off and on) without crashing"
kill -INT "$gdbpid" 2>/dev/null; true
