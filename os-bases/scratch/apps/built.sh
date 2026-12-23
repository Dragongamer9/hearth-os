#!/usr/bin/env bash
# Brings what earlier runs built (../BUILT: a run's id a line, and after it another of its files' names when it isn't
# scratch-built) into OUT, one over the other: of two copies of a file the newer one stays.
#   built.sh OUT      (GH_TOKEN in the environment)
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; out="$1"; mkdir -p "$out"
grep -vE '^\s*(#|$)' "$here/BUILT" | while read -r id name _; do
  rm -rf /tmp/built
  if gh run download "$id" -n "${name:-scratch-built}" -D /tmp/built </dev/null && tar --zstd --keep-newer-files -xf /tmp/built/built.tar.zst -C "$out" 2>/tmp/built.log; then
    echo "::notice title=Built before::from run $id ${name:-}: $(ls "$out" | tr '\n' ' ')"
  else echo "::warning title=Built before::run $id's parts couldn't be used $(tail -2 /tmp/built.log 2>/dev/null)"; fi
  rm -rf /tmp/built
done
# Of two kernels' drivers, only the ones of the kernel that stayed (kernel-version).
v="$(cat "$out/kernel-version" 2>/dev/null)"
if [ -n "$v" ] && compgen -G "$out/modules/lib/modules/$v*" >/dev/null; then
  for d in "$out"/modules/lib/modules/*; do case "$(basename "$d")" in "$v"*) ;; *) echo "older drivers put away: $(basename "$d")"; rm -rf "$d" ;; esac; done
fi
