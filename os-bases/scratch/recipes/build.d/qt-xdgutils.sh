# xdg-utils (xdg-open, xdg-mime, xdg-settings...): shell scripts, put together by their own Makefile. Its manuals need xmlto and a text
# browser, so they are left out.
if ! (./configure --prefix=/usr && make -C scripts scripts) > make.log 2>&1 </dev/null; then echo "error: xdg-utils:"; tail -20 make.log; exit 1; fi
for s in xdg-open xdg-mime xdg-settings xdg-email xdg-icon-resource xdg-desktop-menu xdg-desktop-icon xdg-screensaver; do install -m755 "scripts/$s" "$sys/usr/bin/$s"; done
# What kind a file is, asked of gio (GLib's own list, the one the apps go by): xdg-mime asks "mimetype" or "file" otherwise, and neither
# is here, so xdg-open, and every program that opens a file through it, did nothing at all.
# (the lines between the marks are also what qt/life.sh's workflow puts into a system built before)
# KIND-BEGIN
kind_from_gio() { # XDG-MIME
  awk '/^info_generic\(\)/ {f=1} {print} f && /^\{/ {f=0; n=1
    print "    kind=$(LC_ALL=C gio info -a standard::content-type \"$1\" 2>/dev/null | sed -n \"s/^ *standard::content-type: //p\")"
    print "    if [ -n \"$kind\" ]; then echo \"$kind\"; exit_success; fi"} END {exit !n}' "$1" > "$1.new" && cat "$1.new" > "$1" && rm "$1.new"
}
# KIND-END
kind_from_gio "$sys/usr/bin/xdg-mime" || { echo "error: xdg-mime isn't written the way it was: it can't be told to ask gio"; exit 1; }
