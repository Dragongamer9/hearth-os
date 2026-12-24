#!/bin/bash
# Mantel's network icon (hosts/linux/desktop/shell/NetBtWatch.qml) run in Quickshell with a pretend, slow nmcli: a change
# that comes while a reading is still running must be read (HP Chromebook, Dec 24, 2026: a crossed-out icon stayed while
# Wi-Fi was connected), and nothing is read at rest. The same run with that part taken out must fail, so the test is known
# to see it. Needs quickshell; no screen.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
export QT_QPA_PLATFORM=offscreen
one() { # NAME QML: prints "kind|name|readings at the end|readings during 8 s of rest"
  W=$(mktemp -d); mkdir -p "$W/shell" "$W/bin" "$W/run"; chmod 700 "$W/run"
  cp "$2" "$W/shell/NetBtWatch.qml"
  cat > "$W/shell/shell.qml" <<'Q'
import QtQuick
import Quickshell
ShellRoot {
    readonly property string now: NetBtWatch.netKind + "|" + NetBtWatch.netName
    onNowChanged: console.info("NET=" + now + "=")
    Component.onCompleted: console.info("NET=" + now + "=")
}
Q
  cat > "$W/bin/nmcli" <<N
#!/bin/bash
if [ "\$1" = monitor ]; then n=0; while :; do m=\$(cat $W/events); [ "\$m" = "\$n" ] || { n=\$m; echo changed; }; sleep 0.1; done; fi
echo x >> $W/reads; s=\$(cat $W/state); sleep 3; echo "\$s"
N
  chmod +x "$W/bin/nmcli"
  echo 0 > "$W/events"; : > "$W/reads"; echo 'wifi:connected:Home' > "$W/state"
  XDG_RUNTIME_DIR="$W/run" PATH="$W/bin:$PATH" stdbuf -oL quickshell -p "$W/shell/shell.qml" > "$W/log" 2>&1 & q=$!
  sleep 12                                                   # the first readings are done
  echo 'wifi:disconnected:' > "$W/state"; echo 1 > "$W/events"
  sleep 2.5                                                  # that reading is running now (it takes 3 s), and has "off"
  echo 'wifi:connected (externally):Back\: again' > "$W/state"; echo 2 > "$W/events"
  sleep 9
  a=$(wc -l < "$W/reads"); sleep 8; b=$(wc -l < "$W/reads")
  kill $q 2>/dev/null; wait $q 2>/dev/null
  echo "$(grep -o 'NET=[^=]*=' "$W/log" | tail -1 | tr -d '=' | sed 's/^NET//')|$a|$((b - a))"
  grep -q NET= "$W/log" || echo "::error title=network icon ($1)::it said nothing: $(tail -12 "$W/log" | tr '\n' '|' | cut -c1-1500)" >&2
  pkill -f "$W/bin/nmcli" 2>/dev/null; rm -rf "$W"
}
qml="$ROOT/hosts/linux/desktop/shell/NetBtWatch.qml"
got=$(one real "$qml")
broken=$(mktemp); sed 's/if (nmRead.running) { netAgain = true; return; }/if (nmRead.running) return;/' "$qml" > "$broken"
cmp -s "$qml" "$broken" && { echo "::error title=network icon::the test couldn't take the fix out"; exit 1; }
old=$(one broken "$broken")
case "$got" in "wifi|Back: again|"*"|0") ;; *) echo "::error title=network icon::WRONG: wanted wifi, Back: again and no reading at rest, got $got"; exit 1 ;; esac
case "$old" in "||"*) ;; *) echo "::error title=network icon::WRONG: without the fix it should have stayed offline, got $old"; exit 1 ;; esac
echo "::notice title=network icon::a change during a reading is read, nothing at rest ($got); without the fix: $old"
