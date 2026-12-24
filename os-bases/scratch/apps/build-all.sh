#!/usr/bin/env bash
# Every library in the lists with cbase.sh, going on past one that doesn't build (it's said, left out, and tried again next
# time), so one run finds every problem. What's built counts for scratch-base.yml too: a library's stamp comes from its
# recipe, not from where the recipe was read. Ends with an error when anything is missing.
#   build-all.sh OUT [names left out on purpose...]
set -uo pipefail
from="$(cd "$(dirname "$0")/.." && pwd)"; out="$(realpath -m "$1")"; shift
work="$(mktemp -d)"; cp -a "$from/." "$work/"; bad=()
drop() { sed -i -E "s/^$1([[:space:]])/# left out: $1\1/" "$work"/recipes/list "$work"/recipes/list.d/*.list; }
for n in "$@"; do drop "$n"; done
for _ in $(seq 60); do
  "$work/cbase.sh" "$out" > "$work/log" 2>&1 && { ok=1; break; }
  n="$(grep '^::group::' "$work/log" | grep -v 'header folders' | tail -1 | sed 's/^::group:://; s/ .*//')"
  [ -n "$n" ] || { tail -20 "$work/log"; exit 1; }
  echo "=================== $n didn't build"; sed -n "/^::group::$n /,\$p" "$work/log" | tail -90
  sed -n "/^::group::$n /,\$p" "$work/log" | tail -40 | cut -c1-500 | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::error title=$n didn't build::/"; echo
  bad+=("$n"); drop "$n"
done
grep -h '^::notice title=Not checked yet' "$work/log" | sort -u
echo "built: $(ls "$out"/sysroot/.built-* | wc -l) libraries; not built: ${bad[*]:-none}"
[ ${#bad[@]} -eq 0 ]
