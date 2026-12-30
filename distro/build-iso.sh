#!/usr/bin/env bash
# Build only into disposable filesystem trees, never onto a real target disk.
set -euo pipefail
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
WORK="${LUMENOS_WORK:-/var/tmp/lumenos-build}"
OUT="${LUMENOS_OUT:-$ROOT/distro/out}"
DESKTOP_PACKAGE="${LUMENOS_DESKTOP_PACKAGE:-}"
while (($#)); do
    case "$1" in
        --work-dir) WORK="$2"; shift 2 ;;
        --output-dir) OUT="$2"; shift 2 ;;
        --desktop-package) DESKTOP_PACKAGE="$2"; shift 2 ;;
        *) echo "Unknown argument: $1" >&2; exit 2 ;;
    esac
done
if [[ $EUID != 0 ]]; then
    # Archiso 91 supports subordinate UID/GID namespaces. Rebuilds can run
    # unprivileged once both local packages have been built and cached.
    compgen -G "$WORK/packages/calamares-3.4.3-2-*.pkg.tar.zst" >/dev/null &&
    compgen -G "$WORK/packages/localsend-1.18.2-2-*.pkg.tar.zst" >/dev/null || {
        echo 'Use sudo for the initial isolated compiler/package build.' >&2; exit 1;
    }
fi
[[ -f $DESKTOP_PACKAGE ]] || { echo 'Provide --desktop-package with a tested lumen-desktop package.' >&2; exit 1; }
[[ $(pacman -Qp "$DESKTOP_PACKAGE") == lumen-desktop\ * ]] || exit 1
for tool in mkarchiso mkarchroot arch-nspawn makepkg repo-add curl; do
    command -v "$tool" >/dev/null || { echo "Missing build tool: $tool" >&2; exit 1; }
done
WORK=$(realpath -m "$WORK"); OUT=$(realpath -m "$OUT")
[[ $WORK != / && $OUT != / && $WORK != "$ROOT" ]] || exit 1
mkdir -p "$WORK" "$OUT" "$WORK/packages" "$WORK/sources"
# A separate Arch build root keeps compiler and installer dependencies off the PC.
BUILDROOT="$WORK/compiler/root"
if ! compgen -G "$WORK/packages/calamares-3.4.3-2-*.pkg.tar.zst" >/dev/null && [[ ! -d $BUILDROOT/usr ]]; then
    mkdir -p "$(dirname "$BUILDROOT")"
    mkarchroot "$BUILDROOT" base-devel cmake extra-cmake-modules ninja qt6-tools qt6-translations \
        kcoreaddons kpmcore libpwquality polkit-qt6 python python-yaml qt6-base \
        qt6-declarative qt6-svg qt6-wayland yaml-cpp rsync squashfs-tools
fi
if ! compgen -G "$WORK/packages/calamares-3.4.3-2-*.pkg.tar.zst" >/dev/null; then
    arch-nspawn "$BUILDROOT" /bin/bash -eu -c 'id builder >/dev/null 2>&1 || useradd -m builder; install -d -o builder -g builder /build'
    cp "$ROOT/distro/packages/calamares/PKGBUILD" "$BUILDROOT/build/PKGBUILD"
    # Cache downloads, while makepkg still verifies the pinned SHA-256.
    curl -fL --retry 3 -o "$BUILDROOT/build/calamares-3.4.3.tar.gz" https://codeberg.org/Calamares/calamares/releases/download/v3.4.3/calamares-3.4.3.tar.gz
    arch-nspawn "$BUILDROOT" chown -R builder:builder /build
    arch-nspawn "$BUILDROOT" runuser -u builder -- /bin/bash -c 'cd /build && CMAKE_BUILD_PARALLEL_LEVEL=4 makepkg --noconfirm --cleanbuild'
    cp "$BUILDROOT"/build/calamares-3.4.3-2-*.pkg.tar.zst "$WORK/packages/"
fi
if ! compgen -G "$WORK/packages/localsend-1.18.2-2-*.pkg.tar.zst" >/dev/null; then
    arch-nspawn "$BUILDROOT" /bin/bash -eu -c 'install -d -o builder -g builder /localsend'
    cp "$ROOT/distro/packages/localsend/PKGBUILD" "$BUILDROOT/localsend/PKGBUILD"
    curl -fL --retry 3 -o "$BUILDROOT/localsend/LocalSend-1.18.2-linux-x86-64.tar.gz" https://github.com/localsend/localsend/releases/download/v1.18.2/LocalSend-1.18.2-linux-x86-64.tar.gz
    arch-nspawn "$BUILDROOT" chown -R builder:builder /localsend
    # This recipe only repackages verified upstream binaries. Runtime dependencies
    # are resolved by pacman in the image, not installed in the compiler chroot.
    arch-nspawn "$BUILDROOT" runuser -u builder -- /bin/bash -c 'cd /localsend && makepkg --nodeps --noconfirm'
    cp "$BUILDROOT"/localsend/localsend-1.18.2-2-*.pkg.tar.zst "$WORK/packages/"
fi
# Use a fresh profile/work tree for each image; never trust stale archiso markers.
RUN=$(mktemp -d "$WORK/image-XXXXXXXX")
PROFILE="$RUN/profile"
cp -a "$ROOT/distro/profile" "$PROFILE"
mkdir -p "$RUN/localrepo" "$PROFILE/airootfs/etc/skel/.config/lumen"
cp "$WORK"/packages/*.pkg.tar.zst "$DESKTOP_PACKAGE" "$RUN/localrepo/"
repo-add "$RUN/localrepo/lumen-local.db.tar.gz" "$RUN"/localrepo/*.pkg.tar.zst
sed -i "s|file:///work/distro/localrepo|file://$RUN/localrepo|" "$PROFILE/pacman.conf"
# Source defaults contain a developer monitor override. Keep every display automatic.
awk '/^\[display\./ { example=1 } {print (example && $0!="" && $0!~/^#/ ? "# " $0 : $0)}' \
    "$ROOT/config/default.toml" > "$PROFILE/airootfs/etc/skel/.config/lumen/config.toml"
printf 'Desktop package: %s\nSource: %s\n' "$(basename "$DESKTOP_PACKAGE")" "$(git -C "$ROOT" rev-parse HEAD)" > "$PROFILE/airootfs/usr/share/lumenos/BUILD-INFO"
mkarchiso -v -w "$RUN/work" -o "$OUT" "$PROFILE"
for image in "$OUT"/lumenos-*.iso; do
    (cd "$OUT" && sha256sum "$(basename "$image")" > "$(basename "$image").sha256")
done
# Preserve logs and build roots for inspection; never remove or mount host disks.
if [[ -n ${SUDO_UID:-} ]]; then chown -R "$SUDO_UID:${SUDO_GID:-$SUDO_UID}" "$OUT"; fi
printf '\nlumenOS ISO and SHA-256 written to %s\n' "$OUT"
