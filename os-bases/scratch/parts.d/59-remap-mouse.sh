# What the Hearth Store's Remap and Mouse stand on (the apps themselves stay in the Store): Input Remapper's service, off until a person turns
# it on with a password, and libratbag's ratbagd, which the bus starts when Mouse asks for it. After 58-programs. Sourced by build.sh.
pr_said=""; pr_was="$(du -sk "$root" | cut -f1)"
rw="$out/remap"; rm -rf "$rw/src"; mkdir -p "$rw/dl" "$rw/src"
while read -r f sha url; do
  case "$f" in ''|'#'*) continue ;; esac
  [ -f "$rw/dl/$f" ] || curl -fsSL --retry 3 -o "$rw/dl/$f" "$url"
  echo "$sha  $rw/dl/$f" | sha256sum -c --quiet - || { echo "error: $f isn't what was recorded"; exit 1; }
done < "$here/parity/remap.list"
tar xzf "$rw"/dl/input-remapper-*.tar.gz -C "$rw/src" --strip-components=1
site="$root/usr/lib/hearth/input-remapper"; rm -rf "$site"; mkdir -p "$site" "$root/usr/share/licenses/input-remapper" "$root/usr/share/dbus-1/system.d" "$root/usr/lib/systemd/system"
python3 -m pip install -q --no-deps --no-compile --target "$site" "$rw"/dl/*.whl
cp -a "$rw/src/inputremapper" "$site/"; rm -rf "$site/bin" "$site/inputremapper/gui"
# (of its window, the service asks for the names of its messages and its translations)
mkdir "$site/inputremapper/gui"; : > "$site/inputremapper/gui/__init__.py"; cp -a "$rw/src/inputremapper/gui/gettext.py" "$rw/src/inputremapper/gui/messages" "$site/inputremapper/gui/"; mkdir -p "$site/data"; cp "$rw/src/LICENSE" "$root/usr/share/licenses/input-remapper/"
if find "$site" -name '*.so' | grep -q .; then echo "error: something in Input Remapper isn't plain Python"; exit 1; fi
# (setuptools is only asked where its pictures are; there's no window here)
sed -i 's/^import pkg_resources$/pkg_resources = None/' "$site/inputremapper/configs/data.py"; grep -q '^pkg_resources = None' "$site/inputremapper/configs/data.py" || { echo "error: Input Remapper's data.py changed"; exit 1; }
for n in service control; do
  printf '#!/bin/python3\nimport os, sys\nos.environ.setdefault("DATA_DIR", "/usr/lib/hearth/input-remapper/data")\nsys.path.insert(0, "/usr/lib/hearth/input-remapper")\n%s' \
    "$(sed -n "/^from inputremapper.bin.input_remapper_$n/,\$p" "$rw/src/bin/input-remapper-$n")" > "$root/bin/input-remapper-$n"
  echo >> "$root/bin/input-remapper-$n"; chmod 755 "$root/bin/input-remapper-$n"; grep -q "InputRemapper" "$root/bin/input-remapper-$n" || { echo "error: input-remapper-$n is empty"; exit 1; }
done
# Only root may answer to its name (its own file lets any program do that). It isn't started by a device or a sign-in: Hearth Remap does it.
sed 's#<allow own="inputremapper.Control"/>##; s#<policy context="default">#<policy user="root"><allow own="inputremapper.Control"/></policy>\n  <policy context="default">#' "$rw/src/data/inputremapper.Control.conf" > "$root/usr/share/dbus-1/system.d/inputremapper.Control.conf"
printf '[Unit]\nDescription=Input Remapper, for Hearth Remap\nAfter=dbus.service\n\n[Service]\nType=dbus\nBusName=inputremapper.Control\nExecStart=/usr/bin/input-remapper-service\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=multi-user.target\n' > "$root/usr/lib/systemd/system/input-remapper.service"
mkdir -p "$root/usr/share/hearth/checks"; cp "$here/../../hosts/hearth-ui/apps/remap/keys.json" "$root/usr/share/hearth/checks/remap-keys.json"
pr_size "Input Remapper"
# --- mice
pr_bin ratbagd; cp -a "$sys"/usr/lib/libunistring.so.* "$root/usr/lib/"; cp -a "$sys/usr/share/libratbag" "$root/usr/share/"
mkdir -p "$root/usr/share/dbus-1/system-services"
printf '[D-BUS Service]\nName=org.freedesktop.ratbag1\nExec=/bin/ratbagd\nUser=root\n' > "$root/usr/share/dbus-1/system-services/org.freedesktop.ratbag1.service"
f="$(find "$sys/usr/share/dbus-1" "$sys/etc/dbus-1" -name 'org.freedesktop.ratbag1.conf' 2>/dev/null | head -1)"; cp "$f" "$root/usr/share/dbus-1/system.d/"
for l in $(readelf -d "$root/bin/ratbagd" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do [ -e "$root/usr/lib/$l" ] || { echo "error: ratbagd has no $l"; exit 1; }; done
pr_size "mice (libratbag)"
echo "::notice title=Remap and Mouse::${pr_said% · }"
