#!/usr/bin/env bash
# Hearth's fonts, each checked against what was recorded: fonts.sh KEPT_FOLDER FONTS_FOLDER
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; kept="$1"; to="$2"; mkdir -p "$kept" "$to"
get() { # file url sha256
  [ "$(sha256sum "$kept/$1" 2>/dev/null | cut -d' ' -f1)" = "$3" ] || curl -fsSL --retry 3 -o "$kept/$1" "$2"
  [ "$(sha256sum "$kept/$1" | cut -d' ' -f1)" = "$3" ] || { echo "error: the font $1 isn't what was recorded"; exit 1; }
}
while read -r f url sha; do
  case "$f" in ''|'#'*) continue ;; esac
  get "$f" "$url" "$sha"; cp "$kept/$f" "$to/"
done < "$here/fonts.list"
# Inter and Inter Display, a file for each weight: Hearth's Rust apps don't find the bold ones in a font that has every weight in one file.
get Inter-4.1.zip https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip 9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e
rm -f "$to"/Inter*; unzip -qjo "$kept/Inter-4.1.zip" 'extras/ttf/*.ttf' -d "$to"
test -f "$to/Inter-Bold.ttf" && test -f "$to/InterDisplay-Bold.ttf"
