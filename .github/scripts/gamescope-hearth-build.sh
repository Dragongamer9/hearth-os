#!/bin/bash
# Hearth's gamescope (hosts/gamescope-hearth): Debian's own gamescope from trixie-backports (what Hearth OS installs),
# built the way Debian builds it, with two patches: the cooler's screen leased out (hearth_lease.h), and the keyboard or
# the pointer going to no surface no longer stops it (gamescope-no-surface.patch). Plus the helper that
# shows the cooler's pictures (hearth-cooler-kms). Run in Debian trixie (Hearth OS's own base). Used by
# gamescope-hearth.yml (CI) and quick-update.yml (the Session part carries it, in gamescope/).
#   gamescope-hearth-build.sh <repo root> <out folder>
#   → <out>/gamescope, <out>/gamescopereaper, <out>/hearth-cooler-kms, LICENSE, SOURCE.txt, VERSION
set -euo pipefail
src="$1"; out="$2"
here="$src/hosts/gamescope-hearth"
export DEBIAN_FRONTEND=noninteractive
# Debian's sources (deb-src) for trixie and trixie-backports
sed -i 's/^Types: deb$/Types: deb deb-src/' /etc/apt/sources.list.d/debian.sources
cat > /etc/apt/sources.list.d/backports.sources <<'SRC'
Types: deb deb-src
URIs: http://deb.debian.org/debian
Suites: trixie-backports
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
SRC
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends dpkg-dev devscripts build-essential fakeroot patch ca-certificates \
  libdrm-dev pkg-config libwayland-dev libwayland-bin wayland-protocols >/dev/null
apt-get build-dep -y -qq -t trixie-backports gamescope > /tmp/gs-deps.log 2>&1 \
  || { echo "::error title=Hearth gamescope::its build tools didn't install: $(tail -5 /tmp/gs-deps.log | tr '\n' ' ' | cut -c1-600)"; exit 1; }
work=$(mktemp -d)
cd "$work"
apt-get source -qq -t trixie-backports gamescope > /tmp/gs-source.log 2>&1 \
  || { echo "::error title=Hearth gamescope::Debian's source didn't download: $(tail -3 /tmp/gs-source.log | tr '\n' ' ')"; exit 1; }
cd "$(find . -maxdepth 1 -type d -name 'gamescope-*' | head -1)"
ver=$(dpkg-parsechangelog -S Version)
echo "Debian's gamescope $ver"
cp "$here/hearth_lease.h" src/Backends/hearth_lease.h
patch -p1 --fuzz=2 < "$here/gamescope-hearth-lease.patch" \
  || { echo "::error title=Hearth gamescope::the lease patch doesn't fit Debian's gamescope $ver"; exit 1; }
grep -q 'hearth_lease_start' src/Backends/DRMBackend.cpp
# the keyboard or the pointer given to "no surface" stopped gamescope, and Game Mode with it (Dec 24, 2026)
patch -p1 --fuzz=2 < "$here/gamescope-no-surface.patch" \
  || { echo "::error title=Hearth gamescope::the no-surface patch doesn't fit Debian's gamescope $ver"; exit 1; }
[ "$(grep -c 'notify_clear_focus( wlserver.wlr.seat )' src/wlserver.cpp)" -ge 2 ] || { echo "::error title=Hearth gamescope::the no-surface patch isn't in"; exit 1; }
DEB_BUILD_OPTIONS="nocheck parallel=$(nproc)" dpkg-buildpackage -b -uc -us -nc > /tmp/gs-build.log 2>&1 \
  || { grep -E 'error:|undefined reference|ld returned|dpkg-.*error' /tmp/gs-build.log | sort | uniq -c | sort -rn | head -20 | while read -r l; do echo "::error title=Hearth gamescope build::$l"; done; tail -30 /tmp/gs-build.log; exit 1; }
deb=$(ls ../gamescope_*.deb | head -1)
rm -rf /tmp/gs-x && dpkg-deb -x "$deb" /tmp/gs-x
mkdir -p "$out"
for b in gamescope gamescopereaper; do
  f=$(find /tmp/gs-x -type f -name "$b" | head -1)
  [ -n "$f" ] || { echo "::error title=Hearth gamescope::$b isn't in the built package"; exit 1; }
  install -m755 "$f" "$out/$b"
done
# (with Wayland: in Desktop Mode it asks labwc or Firebox to lend it the cooler's screen)
xml="$(pkg-config --variable=pkgdatadir wayland-protocols)/staging/drm-lease/drm-lease-v1.xml"
gen=$(mktemp -d); wayland-scanner client-header "$xml" "$gen/drm-lease-v1-client-protocol.h"; wayland-scanner private-code "$xml" "$gen/drm-lease-v1.c"
gcc -O2 -Wall -Wextra -Werror -DHEARTH_WAYLAND -I"$gen" -o "$out/hearth-cooler-kms" "$here/hearth-cooler-kms.c" "$gen/drm-lease-v1.c" $(pkg-config --cflags --libs libdrm wayland-client)
"$out/hearth-cooler-kms" --version | grep -qx 'hearth-cooler-kms 2' || { echo "::error title=Hearth gamescope::hearth-cooler-kms doesn't run"; exit 1; }
strip "$out/hearth-cooler-kms"
install -m644 LICENSE "$out/LICENSE" 2>/dev/null || install -m644 debian/copyright "$out/LICENSE"
printf "Hearth's gamescope: Debian's gamescope %s (BSD-2-Clause; Valve and the gamescope authors) with Hearth's lease\nand no-surface patches, and hearth-cooler-kms. Source and patch:\nhttps://github.com/%s/tree/%s/hosts/gamescope-hearth\n" \
  "$ver" "${GITHUB_REPOSITORY:-Dragongamer9/hearth-os}" "${GITHUB_SHA:-bughunt}" > "$out/SOURCE.txt"
echo "$ver" > "$out/VERSION"
grep -qa 'hearth: the cooler' "$out/gamescope" || { echo "::error title=Hearth gamescope::the patch isn't in the program"; exit 1; }
"$out/gamescope" --version 2>&1 | head -2 || { echo "::error title=Hearth gamescope::it doesn't run"; exit 1; }
echo "::notice title=Hearth gamescope::built from Debian's gamescope $ver with the lease and no-surface patches; $(du -sh "$out" | cut -f1)"
