# gamescope (Valve; BSD-2-Clause), what Steam's Game Mode runs in, with Hearth's own change (hosts/gamescope-hearth: the
# cooler's little screen leased out). Its release has no submodules in it: the ones it names are put in place here, each
# pinned to a commit. Run by cbase.sh in the unpacked source.
gs="$PWD"; repo="$here/../.."
sub() { # url, sha256, where
  local d; d="$(fetch "$1" "$2" | tail -1)"; [ -d "$d" ] || exit 1
  rm -rf "${gs:?}/$3"; mkdir -p "$(dirname "$gs/$3")"; mv "$d" "$gs/$3"
}
sub https://github.com/Joshua-Ashton/reshade/archive/696b14cd6006ae9ca174e6164450619ace043283.tar.gz 3aa6feda7773cc8ffa8fb012fe95e6207c776101e29198d0e0d34a0c5e339f6a src/reshade
sub https://github.com/Joshua-Ashton/vkroots/archive/5106d8a0df95de66cc58dc1ea37e69c99afc9540.tar.gz 37b77586e91f7ebee70380dcddd73bf01ae4acef1053e6be41d0485ede022422 subprojects/vkroots
sub https://github.com/Joshua-Ashton/wlroots/archive/c08d99437ec8bb56a703f04ad1ef199502c62d10.tar.gz d1e5bc9a14be16150256a13d443d87cad4ec7dc7619469201cfe6e81a76f7836 subprojects/wlroots
sub https://gitlab.freedesktop.org/emersion/libliftoff/-/releases/v0.5.0/downloads/libliftoff-0.5.0.tar.gz e29af0c9dc765916c1f192f118efffc947af6600178b04d5bccca1901246f83b subprojects/libliftoff
sub https://github.com/KhronosGroup/SPIRV-Headers/archive/refs/tags/vulkan-sdk-1.4.304.0.tar.gz 162b864ebaf339d66953fc2c4ad974bc4f453e0f04155cd3755a85e33f408eee thirdparty/SPIRV-Headers
cd "$gs"
# stb and glm: gamescope's own wrap files name the commit. Fetched here at that commit (the same check as every other
# download); a wrap that names a release file has its sha256 in it, which Meson checks.
for wr in subprojects/*.wrap; do
  grep -q '^\[wrap-git\]' "$wr" || continue
  k="$(basename "$wr" .wrap)"; [ -e "subprojects/$k" ] && continue
  url="$(sed -n 's/^url *= *//p' "$wr" | sed 's/\.git$//')"; rev="$(sed -n 's/^revision *= *//p' "$wr")"; pd="$(sed -n 's/^patch_directory *= *//p' "$wr")"; dn="$(sed -n 's/^directory *= *//p' "$wr")"
  case "$rev" in
    0af55ccecd98d4e5a8d1fad7de25ba429d60e863) want=e7f187d83523f505eb38dd25d297ea6c0d4ed856d733e808f18253f5a8fa88a0 ;; # glm
    5736b15f7ea0ffb08dd38af21067c314d6a3aae9) want=d00921d49b06af62aa6bfb97c1b136bec661dd11dd4eecbcb0da1f6da7cedb4c ;; # stb
    *) want=first ;;
  esac
  case "$url" in https://github.com/*) sub "$url/archive/$rev.tar.gz" "$want" "subprojects/${dn:-$k}" ;; *) echo "error: gamescope's $k comes from $url: look at gamescope.sh"; exit 1 ;; esac
  cd "$gs"; [ -z "$pd" ] || cp -a "subprojects/packagefiles/$pd/." "subprojects/${dn:-$k}/"
done
# Hearth's change. Without it gamescope is Valve's own, which is all most PCs need (only a cooler's screen misses out).
cp "$repo/hosts/gamescope-hearth/hearth_lease.h" src/Backends/hearth_lease.h
if patch -p1 --fuzz=2 --dry-run < "$repo/hosts/gamescope-hearth/gamescope-hearth-lease.patch" > lease.log 2>&1; then
  patch -p1 --fuzz=2 < "$repo/hosts/gamescope-hearth/gamescope-hearth-lease.patch"
else
  echo "::warning title=gamescope::Hearth's cooler screen change doesn't fit gamescope $version; built without it: $(tail -2 lease.log | tr '\n' ' ')"
fi
# Game Mode fell over (Dec 24, 2026: an assert in wlr_seat_keyboard_notify_enter) when the keyboard went to "no surface": a volume
# key pressed while nothing had the keyboard, or a window whose own surface hasn't come yet while a game's Vulkan picture stands
# in for it (games/tests/xnosurface.c). gamescope can't do without this one: if it doesn't fit a new version, look at it
# (that version may have it fixed). Its sum is here so a change of it builds gamescope again.
echo "4c15a69cd257abd281bde8e6cccf0d1d9def4c28ad4755b7a6fd3dca54682f1e  $here/recipes/patches/gamescope-no-surface.patch" | sha256sum -c - >/dev/null || { echo "error: write gamescope-no-surface.patch's new sha256 into gamescope.sh"; exit 1; }
patch -p1 --fuzz=0 < "$here/recipes/patches/gamescope-no-surface.patch" || { echo "error: gamescope-no-surface.patch doesn't fit gamescope $version"; exit 1; }
# shellcheck disable=SC2086
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR meson setup build --cross-file "$cross" --prefix=/usr --libdir=lib --buildtype=release --force-fallback-for=wlroots,libliftoff,vkroots $args > setup.log 2>&1; then
  echo "error: gamescope's meson setup failed:"; tail -30 setup.log; tail -25 build/meson-logs/meson-log.txt; exit 1
fi
# What pkg-config said about Hearth's folders has the build machine's in front of it (where Xwayland is, monitor makers'
# names): in the finished system they're at their usual places.
grep -rlF "$sys/usr" build --include='*.h' --include='*.c' --include='*.cpp' --include='*.hpp' | xargs -r sed -i "s#$sys/usr#/usr#g"
if ! env -u PKG_CONFIG_LIBDIR -u PKG_CONFIG_SYSROOT_DIR ninja -C build > ninja.log 2>&1; then
  echo "error: gamescope didn't build:"; grep -E -A8 'error:|FAILED:|undefined reference' ninja.log | grep -vE '^/.*hearth-g(cc|\+\+) ' | head -70; exit 1
fi
DESTDIR="$sys" meson install -C build --skip-subprojects --no-rebuild > install.log 2>&1 || { echo "error: gamescope didn't install:"; tail -20 install.log; exit 1; }
test -x "$sys/usr/bin/gamescope"
if grep -qaF "$sys/usr/bin/Xwayland" "$sys/usr/bin/gamescope" || ! grep -qaF /usr/bin/Xwayland "$sys/usr/bin/gamescope"; then echo "error: gamescope doesn't look for Xwayland at /usr/bin/Xwayland"; exit 1; fi
