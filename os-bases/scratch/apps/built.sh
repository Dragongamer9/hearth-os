#!/usr/bin/env bash
# Brings what earlier runs built (../BUILT: a run's id a line, and after it another of its files' names when it isn't
# scratch-built) into OUT, one over the other: of two copies of a file the newer one stays.
#   built.sh OUT      (GH_TOKEN in the environment)
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; out="$1"; mkdir -p "$out"
grep -vE '^\s*(#|$)' "$here/BUILT" | while read -r id name _; do
  rm -rf /tmp/built
  if gh run download "$id" -n "${name:-scratch-built}" -D /tmp/built </dev/null && mkdir -p /tmp/built/x && tar --zstd -xf /tmp/built/built.tar.zst -C /tmp/built/x && rm /tmp/built/built.tar.zst \
    && rsync -a --update /tmp/built/x/ "$out/" 2>/tmp/built.log; then
    echo "::notice title=Built before::from run $id ${name:-}: $(ls "$out" | tr '\n' ' ')"
  else echo "::warning title=Built before::run $id's parts couldn't be used $(tail -2 /tmp/built.log 2>/dev/null)"; fi
  rm -rf /tmp/built
done
# Of two kernels' drivers, only the ones of the kernel that stayed (kernel-version).
v="$(cat "$out/kernel-version" 2>/dev/null)"
if [ -n "$v" ] && compgen -G "$out/modules/lib/modules/$v*" >/dev/null; then
  for d in "$out"/modules/lib/modules/*; do case "$(basename "$d")" in "$v"*) ;; *) echo "older drivers put away: $(basename "$d")"; rm -rf "$d" ;; esac; done
fi
# WebKitGTK takes hours: it's on the list only when one of those runs built it (scratch-apps.yml does). Without it Hearth's
# web-view apps are left out, and that's said.
if ls "$out"/sysroot/.built-webkitgtk-* >/dev/null 2>&1; then cp "$here/apps/webkit.list" "$here/recipes/list.d/55-webkit.list"
else echo "::warning title=WebKitGTK::it isn't among the built parts (BUILT): Hearth's web-view apps are left out of this one"; fi
# A library that's built twice in two ways (bare first, then again with what came after it) must end as the second one, whichever run's
# copy was newest: when several runs were laid over each other, those are built again.
if [ "$(grep -cE '^[0-9]+\s*(scratch-built)?$' "$here/BUILT")" -gt 1 ]; then
  cat "$here"/recipes/list "$here"/recipes/list.d/*.list | awk '!/^#/ && NF>4 {$1=$1; if (!s[$0]++ && n[$1]++ == 1) print $1, $2}' | while read -r n v; do rm -f "$out/sysroot/.built-$n-$v-"*; echo "built again: $n $v"; done
fi
# logind's (elogind's) udev rules go over udev's own of the same name: when udev was built again later, so is elogind.
u="$(ls -t "$out"/sysroot/.built-udev-* 2>/dev/null | head -1)"; e="$(ls -t "$out"/sysroot/.built-elogind-* 2>/dev/null | head -1)"
[ -n "$u" ] && [ -n "$e" ] && [ "$u" -nt "$e" ] && { rm -f "$out"/sysroot/.built-elogind-*; echo "built again: elogind (udev is newer)"; }
# Made before the compiler was mended (toolchain.sh: the stack guard), so it can't be loaded: built again.
grep -l __stack_chk_guard "$out"/sysroot/usr/lib/*.so.*.* 2>/dev/null | sed "s#$out/sysroot##; s/^/made before the compiler was mended: /"
grep -qs __stack_chk_guard "$out"/sysroot/usr/lib/libFLAC.so.* && rm -f "$out"/sysroot/.built-flac-*
# Python's recipe also makes one for the build machine (out/host/python): without that, Python is built again.
[ -x "$out/host/python/bin/python3" ] || rm -f "$out"/sysroot/.built-python-3*
exit 0
