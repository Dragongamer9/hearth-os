# Games: Decky Loader with Hearth Sync, Hearth Link and Hearth Music in Steam's Game Mode, set up as on the Debian edition
# (os-bases/peppermint/build.sh): the same release and checksum, the same service, started by nimbus-session only while Steam's
# Game Mode runs, never at a start of the PC. Steam isn't in this system and works the same without any of it. Sourced by build.sh.
repo="$here/../.."
conf() { sed -n "s/^$1 = //p" "$here/games/versions.conf"; }
for k in version:DECKY_VERSION sha256:DECKY_SHA256; do
  [ "$(conf "decky.${k%%:*}")" = "$(sed -n "s/^${k#*:}=//p" "$here/../peppermint/build.sh")" ] || { echo "error: games/versions.conf's Decky isn't Hearth OS's (${k%%:*})"; exit 1; }
done
mkdir -p "$out/downloads" "$root/usr/lib/hearth-decky" "$root/usr/share/licenses/decky-loader" "$root/usr/lib/systemd/system"
get() { # url, sha256, file
  if [ "$(sha256sum "$3" 2>/dev/null | cut -d' ' -f1)" != "$2" ]; then curl -fsSL --retry 5 -o "$3" "$1"; fi
  echo "$2  $3" | sha256sum -c - >/dev/null || { echo "error: $(basename "$3") isn't what was recorded"; exit 1; }
}
get "$(conf decky.url)" "$(conf decky.sha256)" "$out/downloads/PluginLoader"
get "$(conf decky.license)" "$(conf decky.license.sha256)" "$out/downloads/decky-LICENSE"
# (byte for byte as it's released: it carries its own Python at its end, which strip would cut off, so this comes after parts.d/50-apps.sh)
install -m755 "$out/downloads/PluginLoader" "$root/usr/lib/hearth-decky/PluginLoader"; conf decky.version > "$root/usr/lib/hearth-decky/version"
install -m644 "$out/downloads/decky-LICENSE" "$root/usr/share/licenses/decky-loader/LICENSE"
install -m644 "$repo/os/system_files/usr/lib/systemd/system/hearth-decky@.service" "$root/usr/lib/systemd/system/"
[ -x "$root/usr/libexec/nimbus/hearth-decky" ] || install -Dm755 "$repo/os/system_files/usr/libexec/nimbus/hearth-decky" "$root/usr/libexec/nimbus/hearth-decky"

# --- Hearth's plugins, each built from its source here (Node on the build machine only) and packed by its own package.sh
command -v pnpm >/dev/null || sudo npm install -g pnpm@9 >/dev/null
for p in sync link music; do
  n="decky-hearth-$p"
  (cd "$repo/hosts/$n" && pnpm install --no-frozen-lockfile && pnpm build && ./package.sh "$out/decky") > "$out/$n.log" 2>&1 || { echo "error: $n didn't build: $(tail -15 "$out/$n.log")"; exit 1; }
  rm -rf "$root/usr/share/hearth/$n"; mkdir -p "$root/usr/share/hearth"; cp -a "$out/decky/$n" "$root/usr/share/hearth/"; chmod -R a+rX "$root/usr/share/hearth/$n"
  [ -s "$root/usr/share/hearth/$n/dist/index.js" ] && [ -f "$root/usr/share/hearth/$n/plugin.json" ] || { echo "error: $n isn't whole"; exit 1; }
done
# Their daily look for newer ones, as you (it does nothing unless "Update plugins automatically" is on).
u="$root/usr/lib/systemd/user"; mkdir -p "$u/timers.target.wants"
cp "$repo"/os/system_files/usr/lib/systemd/user/hearth-plugin-updates.{service,timer} "$u/"; ln -sfn ../hearth-plugin-updates.timer "$u/timers.target.wants/hearth-plugin-updates.timer"

# --- the games Hearth knows about, for Hearth Sync (games/library, Rust: hosts/hearth-core without a window)
cbuild "$here/games/library/Cargo.toml"
install -m755 "$out/target-c/$CT/release/hearth-library" "$root/bin/hearth-library"
mkdir -p "$root/usr/share/hearth/checks.d/games"; conf decky.sha256 > "$root/usr/share/hearth/checks.d/games/decky.sha256"
echo "::notice title=Decky::$(cat "$root/usr/lib/hearth-decky/version"), $(du -h "$root/usr/lib/hearth-decky/PluginLoader" | cut -f1); plugins: $(ls -d "$root"/usr/share/hearth/decky-hearth-* | xargs -n1 basename | tr '\n' ' '); hearth-library $(du -h "$root/bin/hearth-library" | cut -f1)"
