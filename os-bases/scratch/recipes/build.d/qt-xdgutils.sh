# xdg-utils (xdg-open, xdg-mime, xdg-settings...): shell scripts, put together by their own Makefile. Its manuals need xmlto and a text
# browser, so they are left out.
if ! (./configure --prefix=/usr && make -C scripts scripts) > make.log 2>&1 </dev/null; then echo "error: xdg-utils:"; tail -20 make.log; exit 1; fi
for s in xdg-open xdg-mime xdg-settings xdg-email xdg-icon-resource xdg-desktop-menu xdg-desktop-icon xdg-screensaver; do install -m755 "scripts/$s" "$sys/usr/bin/$s"; done
