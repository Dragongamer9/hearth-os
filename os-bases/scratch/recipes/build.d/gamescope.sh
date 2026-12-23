# gamescope (Valve; BSD-2-Clause), what Steam's Game Mode runs in, with Hearth's own change (hosts/gamescope-hearth: the
# cooler's little screen leased out). Its release has no submodules in it: the ones it names are put in place here, each
# pinned to a commit. Run by cbase.sh in the unpacked source.
gs="$PWD"; repo="$here/../.."
sub() { # url, sha256, where
  local d; d="$(fetch "$1" "$2" | tail -1)"; [ -d "$d" ] || exit 1
  rm -rf "${gs:?}/$3"; mkdir -p "$(dirname "$gs/$3")"; mv "$d" "$gs/$3"
}
sub https://github.com/Joshua-Ashton/reshade/archive/696b14cd6006ae9ca174e6164450619ace043283.tar.gz first src/reshade
sub https://github.com/Joshua-Ashton/vkroots/archive/5106d8a0df95de66cc58dc1ea37e69c99afc9540.tar.gz first subprojects/vkroots
sub https://github.com/Joshua-Ashton/wlroots/archive/c08d99437ec8bb56a703f04ad1ef199502c62d10.tar.gz first subprojects/wlroots
sub https://gitlab.freedesktop.org/emersion/libliftoff/-/releases/v0.5.0/downloads/libliftoff-0.5.0.tar.gz first subprojects/libliftoff
sub https://github.com/KhronosGroup/SPIRV-Headers/archive/refs/tags/vulkan-sdk-1.4.304.0.tar.gz 2a563c9dd926c804d91d7b84c59516678ccb32d039038049fc20eb22547c88fb thirdparty/SPIRV-Headers
cd "$gs"
# stb and glm: gamescope's own wrap files name the commit. Fetched here at that commit (the same check as every other
# download); a wrap that names a release file has its sha256 in it, which Meson checks.
for wr in subprojects/*.wrap; do
  grep -q '^\[wrap-git\]' "$wr" || continue
  k="$(basename "$wr" .wrap)"; [ -e "subprojects/$k" ] && continue
  url="$(sed -n 's/^url *= *//p' "$wr" | sed 's/\.git$//')"; rev="$(sed -n 's/^revision *= *//p' "$wr")"; pd="$(sed -n 's/^patch_directory *= *//p' "$wr")"; dn="$(sed -n 's/^directory *= *//p' "$wr")"
  case "$url" in https://github.com/*) sub "$url/archive/$rev.tar.gz" first "subprojects/${dn:-$k}" ;; *) echo "error: gamescope's $k comes from $url: look at gamescope.sh"; exit 1 ;; esac
  cd "$gs"; [ -z "$pd" ] || cp -a "subprojects/packagefiles/$pd/." "subprojects/${dn:-$k}/"
done
# Hearth's change. Without it gamescope is Valve's own, which is all most PCs need (only a cooler's screen misses out).
cp "$repo/hosts/gamescope-hearth/hearth_lease.h" src/Backends/hearth_lease.h
if patch -p1 --fuzz=2 --dry-run < "$repo/hosts/gamescope-hearth/gamescope-hearth-lease.patch" > lease.log 2>&1; then
  patch -p1 --fuzz=2 < "$repo/hosts/gamescope-hearth/gamescope-hearth-lease.patch"
else
  echo "::warning title=gamescope::Hearth's cooler screen change doesn't fit gamescope $version; built without it: $(tail -2 lease.log | tr '\n' ' ')"
fi
# shellcheck disable=SC2086
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --buildtype=release --force-fallback-for=wlroots,libliftoff,vkroots $args > setup.log 2>&1; then
  echo "error: gamescope's meson setup failed:"; tail -30 setup.log; tail -25 build/meson-logs/meson-log.txt; exit 1
fi
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1; then
  echo "error: gamescope didn't build:"; grep -E -A8 'error:|FAILED:|undefined reference' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -70; exit 1
fi
DESTDIR="$sys" meson install -C build --skip-subprojects --no-rebuild > install.log 2>&1 || { echo "error: gamescope didn't install:"; tail -20 install.log; exit 1; }
test -x "$sys/usr/bin/gamescope"
