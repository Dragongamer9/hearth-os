# Brackhorn Desktop (github.com/Brackhorn/Desktop, GPL-3.0-or-later, all Rust, based on Lumen by slycat555): the desktop and its own apps.
# nimbus-session starts it wherever it's installed. Its commit is in session/sources.list. Sourced by build.sh with $root, $sys, $out, $here and
# cbuild, after 30-session.sh (ses_get).
bd_bin="$out/ses-bin/brackhorn-desktop"
bd_want="$(grep '^brackhorn-desktop ' "$here/session/sources.list" | sha1sum | cut -c1-16)"
if [ "$(cat "$bd_bin/built-from" 2>/dev/null)" != "$bd_want" ]; then
  bd="$(ses_get brackhorn-desktop)"; rm -rf "$bd_bin"; mkdir -p "$bd_bin/applications"
  bd_build() {
    CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_LTO=off cbuild "$bd/Cargo.toml" --workspace --bins > "$out/brackhorn-desktop.log" 2>&1 \
      || { echo "error: Brackhorn Desktop didn't build:"; { grep -A14 -E '^error' "$out/brackhorn-desktop.log" || tail -30 "$out/brackhorn-desktop.log"; } | head -60; exit 1; }
  }
  bd_build
  # x11-dl writes down where the X11 libraries are on this machine: where they'll be instead, and what uses it built again.
  bd_x11="$(find "$out/target-c/$CT/release/build" -path '*x11-dl*' -name config.rs -exec grep -lF "$sys/usr/" {} + 2>/dev/null || true)"
  if [ -n "$bd_x11" ]; then sleep 1; sed -i "s#$sys/usr/#/usr/#g" $bd_x11; bd_build; fi
  for b in $(cd "$bd" && sed -n 's/^name = "\(brackhorn[a-z-]*\)"/\1/p' Cargo.toml apps/*/Cargo.toml | sort -u); do
    [ -x "$out/target-c/$CT/release/$b" ] && install -m755 "$out/target-c/$CT/release/$b" "$bd_bin/$b" && "$sstrip" "$bd_bin/$b"
  done
  for b in brackhorn brackhorn-files brackhorn-settings brackhorn-terminal brackhorn-videos brackhorn-viewer brackhorn-notepad brackhorn-music brackhorn-programs; do [ -x "$bd_bin/$b" ] || { echo "error: Brackhorn Desktop came without $b"; exit 1; }; done
  find "$bd/apps" -name 'brackhorn-*.desktop' -exec cp {} "$bd_bin/applications/" \;
  cp "$bd"/apps/*/*.svg "$bd_bin/applications/"
  # (each of its apps has an icon of its own, the same one the desktop draws)
  for i in "$bd"/assets/icons/*.svg; do n="$(basename "$i")"; grep -qx "Icon=brackhorn-${n%.svg}" "$bd_bin"/applications/*.desktop && cp "$i" "$bd_bin/applications/brackhorn-$n" || true; done
  cp "$bd/assets/wallpaper.jpg" "$bd/LICENSE" "$bd/CREDITS.md" "$bd_bin/"
  cp "$bd"/apps/*/*.policy "$bd_bin/"
  mkdir -p "$bd_bin/wallpapers"; cp "$bd"/assets/wallpapers/*.jpg "$bd_bin/wallpapers/"
  echo "$bd_want" > "$bd_bin/built-from"
fi
mkdir -p "$root/usr/lib/brackhorn" "$root/usr/share/brackhorn" "$root/usr/share/applications" "$root/usr/share/licenses/brackhorn-desktop"
find "$bd_bin" -maxdepth 1 -type f -perm -u+x -exec install -m755 {} "$root/usr/lib/brackhorn/" \;
install -m644 "$bd_bin"/applications/*.desktop "$root/usr/share/applications/"
# (the desktop finds its own apps beside itself; everybody else needs where they are)
sed -i -E 's#^Exec=(brackhorn-)#Exec=/usr/lib/brackhorn/\1#; s#^TryExec=(brackhorn-)#TryExec=/usr/lib/brackhorn/\1#' "$root"/usr/share/applications/brackhorn-*.desktop
# (the desktop from before has its own Settings, Files and the rest: these show on Brackhorn Desktop alone)
sed -i '/^\[Desktop Entry\]/a OnlyShowIn=Brackhorn;' "$root"/usr/share/applications/brackhorn-*.desktop
# (their pictures, for every other program's menus: the desktop draws its own)
mkdir -p "$root/usr/share/icons/hicolor/scalable/apps"; for i in "$here"/session/icons/*.svg "$bd_bin"/applications/*.svg; do install -m644 "$i" "$root/usr/share/icons/hicolor/scalable/apps/"; done     # (one that both have: the desktop's own)
install -m644 "$bd_bin/wallpaper.jpg" "$root/usr/share/brackhorn/"
mkdir -p "$root/usr/share/brackhorn/wallpapers"; install -m644 "$bd_bin"/wallpapers/*.jpg "$root/usr/share/brackhorn/wallpapers/"
install -m644 "$bd_bin/LICENSE" "$bd_bin/CREDITS.md" "$root/usr/share/licenses/brackhorn-desktop/"
# (what Notepad asks for to save a file of the system)
install -Dm644 -t "$root/usr/share/polkit-1/actions/" "$bd_bin"/*.policy
bd_here="$(grep -aoE "$sys/usr/[[:print:]]*" "$root"/usr/lib/brackhorn/* | cut -c1-300 | sort -u | head -8 || true)"
if [ -n "$bd_here" ]; then echo "error: Brackhorn Desktop looks for things in the build machine's folders:"; echo "$bd_here"; exit 1; fi
echo "::notice title=Brackhorn Desktop::$(ls "$root/usr/lib/brackhorn" | wc -l) programs, $(du -sh "$root/usr/lib/brackhorn" | cut -f1)"

# What its Settings needs besides: "Quiet the room" (a small plugin of ours for PipeWire, hosts/hearth-quiet) and "Clean up by itself".
bd_repo="$(cd "$here/../.." && pwd)"
cbuild "$bd_repo/hosts/hearth-quiet/Cargo.toml" > "$out/hearth-quiet.log" 2>&1 || { echo "error: Quiet the room didn't build:"; tail -30 "$out/hearth-quiet.log"; exit 1; }
install -Dm755 "$out/target-c/$CT/release/libhearth_quiet.so" "$root/usr/lib/hearth/libhearth_quiet.so"; "$sstrip" --strip-unneeded "$root/usr/lib/hearth/libhearth_quiet.so"
ls "$root"/usr/lib/pipewire-0.3/libpipewire-module-filter-chain.so "$root"/usr/lib/spa-0.2/filter-graph/libspa-filter-graph*ladspa.so >/dev/null \
  || { echo "error: PipeWire came without its filter chain or its LADSPA plugins: Quiet the room can't work ($(ls "$root/usr/lib/spa-0.2/filter-graph" 2>&1 | tr '\n' ' '))"; exit 1; }
bd_u="$root/usr/lib/systemd/user"; mkdir -p "$bd_u/timers.target.wants"
install -m644 "$bd_repo"/os/system_files/usr/lib/systemd/user/hearth-{quiet-room.service,tidy.service,tidy.timer} "$bd_repo"/os/system_files/usr/lib/systemd/user/brackhorn-access.service "$bd_u/"; ln -sfn ../hearth-tidy.timer "$bd_u/timers.target.wants/hearth-tidy.timer"
# Spelling is on until somebody turns it off (Settings, Time and language).
[ -f "$root/etc/skel/.config/KDE/Sonnet.conf" ] || { mkdir -p "$root/etc/skel/.config/KDE"; printf '[General]\ncheckerEnabledByDefault=true\nbackgroundCheckerEnabled=true\ndefaultLanguage=en_US\n' > "$root/etc/skel/.config/KDE/Sonnet.conf"; }
