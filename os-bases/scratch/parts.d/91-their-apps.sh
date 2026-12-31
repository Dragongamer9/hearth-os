# The desktop's own apps are the ones people get, not ours that do the same (apps/their-apps.py), and every program's Open window is its own.
# Sourced by build.sh with $root and $here, after everything that puts apps in.
if [ -x "$root/usr/lib/brackhorn/brackhorn" ]; then
  ta_said="$(python3 -B "$here/apps/their-apps.py" "$root")" || { echo "$ta_said"; exit 1; }
  echo "::notice title=The desktop's own apps::$ta_said"
  ta_p="$root/usr/share/xdg-desktop-portal"; mkdir -p "$ta_p/portals" "$root/usr/share/dbus-1/services"
  [ -x "$root/usr/lib/brackhorn/brackhorn-portal" ] && [ -x "$root/usr/lib/brackhorn/brackhorn-picker" ] || { echo "error: Brackhorn Desktop came without its Open window"; exit 1; }
  printf '[portal]\nDBusName=org.freedesktop.impl.portal.desktop.brackhorn\nInterfaces=org.freedesktop.impl.portal.FileChooser;\nUseIn=Brackhorn;\n' > "$ta_p/portals/brackhorn.portal"
  printf '[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser=brackhorn\norg.freedesktop.impl.portal.ScreenCast=wlr\norg.freedesktop.impl.portal.Screenshot=wlr\n' > "$ta_p/brackhorn-portals.conf"
  grep '^org.freedesktop.impl.portal.Secret=' "$ta_p/nimbus-portals.conf" >> "$ta_p/brackhorn-portals.conf" || true
  printf '[D-BUS Service]\nName=org.freedesktop.impl.portal.desktop.brackhorn\nExec=/usr/lib/brackhorn/brackhorn-portal\n' > "$root/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.brackhorn.service"
fi
