#!/usr/bin/env bash
# Every program Mantel and its helpers start is on qt/programs.list (there, another part's, or missing and why), so a new one can't
# be forgotten; and Mantel's Python helpers import nothing the system doesn't have.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"; repo="$(cd "$here/../.." && pwd)"; out="$(realpath "$1")"
python3 "$here/qt/programs.py" "$repo" check
root="$out/root"; bad=0
while read -r n kind _; do
  case "$n" in ''|'#'*) continue ;; esac
  [ "$kind" = have ] && [ ! -e "$root/bin/$n" ] && [ ! -L "$root/bin/$n" ] && { echo "$n isn't in the system"; bad=1; }
done < "$here/qt/programs.list"
# Every helper that's a script may be run (Home server's drives said "Not allowed" when one couldn't).
while read -r f; do [ -x "$f" ] || { echo "${f#"$root"} can't be run"; bad=1; }; done < <(find "$root/usr/libexec" "$root/usr/share/nimbus/desktop" -type f -exec sh -c 'for f; do [ "$(head -c2 "$f" | tr -d "\0")" != "#!" ] || echo "$f"; done' _ {} +)
# Nothing in the system still needs a library that isn't there (Qt, its plug-ins, Python's modules, every program).
need="$(find "$root/bin" "$root/usr/lib" -type f \( -perm -u+x -o -name '*.so*' \) -exec sh -c 'for f; do readelf -d "$f" 2>/dev/null | sed -n "s|.*(NEEDED).*\[\(.*\)\]|\1 $f|p"; done' _ {} + | sort -u)"
have="$(find "$root/usr/lib" "$root/lib" -name '*.so*' -printf '%f\n' | sort -u)"
lost="$(echo "$need" | grep . | awk 'NR==FNR{k[$1]=1; next} !($1 in k)' <(echo "$have") - | sed "s|$root||" || true)"
[ -z "$lost" ] || { echo "libraries asked for that aren't in the system:"; echo "$lost" | head -40; bad=1; }
du -sh "$root/usr/lib/qt6" "$root/usr/lib/python3.13" "$root/usr/share/fonts" "$root/usr/share/icons" "$root/usr/share/nimbus" 2>/dev/null | awk '{print $1, $2}' | sed "s|$root||" | tr '\n' ' '; echo
[ $bad = 0 ]
