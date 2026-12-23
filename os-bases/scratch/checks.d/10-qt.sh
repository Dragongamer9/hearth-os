#!/bin/sh
# The qt part, inside the running system: the programs Mantel's helpers start, Python and its modules, Quickshell, and every one of
# Mantel's QML files on this Qt. The session part starts Mantel for real.
export PATH=/bin:/usr/bin HOME=/tmp/qt-home XDG_RUNTIME_DIR=/tmp/qt-run LC_ALL=C.UTF-8 PYTHONDONTWRITEBYTECODE=1
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
bad=0
no() { echo "WRONG: $*"; bad=1; }
q=/usr/share/hearth/qt; d=/usr/share/nimbus/desktop/shell

# Programs: the list's own (have) must be there; others' are said.
gone=""
while read -r n kind why; do
  case "$n" in ''|'#'*) continue ;; esac
  [ -x "/bin/$n" ] && continue
  case "$kind" in
    have) no "$n isn't here" ;;
    missing) ;;
    *) gone="$gone $n($kind)" ;;
  esac
done < $q/programs.list
echo "not here yet, other parts':$gone"
# They run (a library that's missing says so here).
for c in "jq --version" "gawk --version" "grep --version" "sed --version" "tar --version" "gzip --version" "xz --version" "zstd --version" "find --version" "less --version" "ps --version" \
  "grim -h" "slurp -h" "wl-copy --version" "wlr-randr --help" "playerctl --version" "qrencode --version" "foot --version" "gio version" "rsvg-convert --version" "xmllint --version" "lspci --version" "fc-match Inter"; do
  out=$($c 2>&1 </dev/null); code=$?
  case "$out" in *"error while loading"*|*"cannot open shared"*) no "$c: $out" ;; esac
  [ $code -gt 125 ] && no "$c ended with $code: $out"
done
[ "$(printf '{"a":{"b":7}}' | jq .a.b)" = 7 ] || no "jq"
[ "$(printf 'x 1\ny 2\n' | awk '{s+=$2} END{print s}')" = 3 ] || no "awk"
echo hearth | gzip | gunzip | grep -q hearth || no "gzip"
fc-match Inter | grep -q Inter || no "the font Inter: $(fc-match Inter)"
fc-match "Noto Sans CJK JP" | grep -q CJK || no "the CJK fonts: $(fc-match 'Noto Sans CJK JP')"
fc-match monospace | grep -q "DejaVu Sans Mono" || no "monospace is $(fc-match monospace)"
rsvg-convert -w 32 /usr/share/icons/hicolor/scalable/apps/hearth-settings.svg -o /tmp/qt-icon.png && [ -s /tmp/qt-icon.png ] || no "rsvg-convert"

# Python, with everything Mantel's helpers import.
python3 - <<'P' || no "Python"
import sys, ssl, sqlite3, ctypes, lzma, bz2, zlib, json, hashlib, socket, threading, urllib.request, select, fcntl, termios, pwd, curses
print("Python", sys.version.split()[0], "·", ssl.OPENSSL_VERSION, "· SQLite", sqlite3.sqlite_version)
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib, GObject
assert Gio.File.new_for_path("/etc/os-release").query_exists(None)
assert GLib.Variant("(si)", ("a", 1)).unpack() == ("a", 1)
import dbus, dbus.service, dbus.mainloop.glib
import evdev; assert evdev.ecodes.KEY_A == 30
import yaml; assert yaml.safe_load("a: [1, 2]") == {"a": [1, 2]}
print("gi", gi.__version__, "· dbus", dbus.__version__, "· evdev · yaml", yaml.__version__)
P
# Each helper is Python this Python understands.
python3 - $d <<'P' || no "a helper isn't understood by this Python"
import ast, os, sys, warnings
warnings.simplefilter("ignore")
n = bad = 0
for name in sorted(os.listdir(sys.argv[1])):
    p = os.path.join(sys.argv[1], name)
    if os.path.isfile(p):
        b = open(p, "rb").read()
        if name.endswith(".py") or b"python" in b[:60].split(b"\n")[0]:
            n += 1
            try: compile(b, p, "exec", ast.PyCF_ONLY_AST)
            except SyntaxError as e: bad += 1; print("BAD", name, e)
print(n, "helpers read,", bad, "bad")
sys.exit(1 if bad else 0)
P

# Quickshell, and Mantel's files.
quickshell --version || no "quickshell --version"
rm -rf /tmp/qt-mantel; cp -a $d /tmp/qt-mantel && cp $q/check.qml /tmp/qt-mantel/shell.qml
files=$(cd $d && ls *.qml | grep -vxE 'shell.qml|SetBootVideo.qml' | tr '\n' ':')   # (SetBootVideo wants QtMultimedia, and Settings goes on without it)
pics=/usr/share/backgrounds/hearth/hearth-cat.jpg:/usr/share/icons/hicolor/48x48/apps/hearth-files.png:/usr/share/icons/hicolor/scalable/apps/hearth-settings.svg

# Mantel's windows are panels on a Wayland desktop, and Quickshell only knows them there: labwc without a screen, or (until the
# session part's labwc is in) Firehold on the test PC's screen. The mark says the desktop is up, and its name.
export QT_CHECK_FILES="$files" QT_CHECK_PICTURES="$pics"
desk=/tmp/qt-desk; rm -f $desk; mkdir -p /tmp/qt-labwc
mark='echo $WAYLAND_DISPLAY > /tmp/qt-desk.new; mv /tmp/qt-desk.new /tmp/qt-desk; exec sleep 600'
comp=""; seat=""; how=""
if command -v labwc >/dev/null; then
  how=labwc; echo '<labwc_config/>' > /tmp/qt-labwc/rc.xml
  WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 labwc -C /tmp/qt-labwc -s "sh -c '$mark'" > /tmp/qt-comp.log 2>&1 &
  comp=$!
elif command -v firehold-comp >/dev/null; then
  how=Firehold; seatd -u root > /tmp/qt-seatd.log 2>&1 &
  seat=$!; sleep 1
  LIBSEAT_BACKEND=seatd MESA_LOADER_DRIVER_OVERRIDE=kms_swrast firehold-comp --tty-udev --no-xwayland -- sh -c "$mark" > /tmp/qt-comp.log 2>&1 &
  comp=$!
fi
n=0; while [ -n "$comp" ] && [ ! -s $desk ] && [ $n -lt 40 ]; do sleep 0.5; n=$((n+1)); done
if [ -s $desk ]; then
  echo "on $how, $(cat $desk)"
  WAYLAND_DISPLAY=$(cat $desk) QT_CHECK_WINDOW=1 QT_QPA_PLATFORM=wayland QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 timeout 300 quickshell -p /tmp/qt-mantel > /tmp/qt-check.log 2>&1
  grep -q 'QT-CHECK drawn with OpenGL, picture saved' /tmp/qt-check.log || no "no window drawn with OpenGL"
else
  no "no Wayland desktop to try Mantel's windows on (${how:-neither labwc nor Firehold is here})"; tail -5 /tmp/qt-comp.log 2>/dev/null | cut -c1-300
fi
for p in $comp $seat; do kill $p 2>/dev/null; done
grep -o 'QT-CHECK .*' /tmp/qt-check.log | cut -c1-400 | head -25
grep -q 'QT-CHECK DONE .* 0 bad' /tmp/qt-check.log || { no "Mantel's files on this Quickshell"; grep -v QT-CHECK /tmp/qt-check.log | tail -12 | cut -c1-400; }
rm -rf /tmp/qt-mantel
[ $bad = 0 ]
