#!/bin/bash
# hearth-stream.yml's e2e job: hearth-stream-host on a headless desktop (sway, an ordinary user), a stand-in player
# (hearth-stream-e2e.py) against it, then the pictures it got decoded by GStreamer.
set -u
ROOT="$PWD"
chmod +x "$ROOT/bin/hearth-stream-host"
id ci >/dev/null 2>&1 || useradd -m ci
mkdir -p /tmp/xdg-ci && chown ci /tmp/xdg-ci && chmod 700 /tmp/xdg-ci
chmod -R a+rX "$ROOT/bin" "$ROOT/.github"
cat > /tmp/sway.conf <<EOF
output HEADLESS-1 resolution 1920x1080 position 0 0 bg #1a4f8b solid_color
default_border none
exec foot -e sh -c 'while :; do date +%T.%N; sleep 0.05; done'
EOF
cat > /tmp/inner.sh <<'INNER'
#!/bin/bash
set -u
ROOT="$1"
export XDG_RUNTIME_DIR=/tmp/xdg-ci HOME=/home/ci WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
sway -c /tmp/sway.conf >/tmp/sway.log 2>&1 &
for i in $(seq 1 100); do ls "$XDG_RUNTIME_DIR"/wayland-* >/dev/null 2>&1 && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
[ -n "$WAYLAND_DISPLAY" ] || { echo "::error title=sway::no Wayland screen: $(tail -5 /tmp/sway.log | tr '\n' '|')"; exit 1; }
sleep 1
echo "::notice title=check::$("$ROOT/bin/hearth-stream-host" check 2>&1 | tail -1)"
"$ROOT/bin/hearth-stream-host" serve --port 47789 --for ci-player >/tmp/host.log 2>&1 &
HOST=$!
python3 "$ROOT/.github/scripts/hearth-stream-e2e.py" 47789 /tmp/pictures.bin
rc=$?
for i in $(seq 1 50); do kill -0 $HOST 2>/dev/null || break; sleep 0.1; done
if kill -0 $HOST 2>/dev/null; then echo "::error title=host::still running 5 s after Bye"; kill $HOST; rc=1; else wait $HOST; hc=$?; [ $hc = 0 ] || { echo "::error title=host::exited $hc"; rc=1; }; fi
tail -20 /tmp/host.log | while read -r l; do echo "::notice title=host log::$l"; done
exit $rc
INNER
chmod 755 /tmp/inner.sh
runuser -u ci -- /tmp/inner.sh "$ROOT"
rc=$?
# The pictures must be a stream GStreamer can play (whichever codec the host picked).
if [ -s /tmp/pictures.bin ]; then
  for parse in "h264parse ! avdec_h264" "h265parse ! avdec_h265"; do
    if timeout 60 gst-launch-1.0 filesrc location=/tmp/pictures.bin ! $parse ! fakesink sync=false >/tmp/dec.log 2>&1; then
      echo "::notice title=decoded::$parse: $(grep -c . /tmp/dec.log) lines, $(stat -c %s /tmp/pictures.bin) bytes"; ok=1; break
    fi
  done
  [ "${ok:-0}" = 1 ] || { echo "::error title=decode::GStreamer couldn't play the pictures: $(tail -3 /tmp/dec.log | tr '\n' '|')"; rc=1; }
else
  echo "::error title=decode::no pictures arrived"; rc=1
fi
exit $rc
