#!/usr/bin/env bash
# An iPhone's pictures (HEIC) as Photos opens them: hearth-handy's heif-dec with this system's own FFmpeg, beside libheif's answer for the same
# file: the same size, the same way up, the same picture. The pictures are other projects' own test files, fetched for this.   59-phone-pictures.sh OUT
set -euo pipefail
out="$(realpath "$1")"; r="$out/root"; w="$(mktemp -d)"
sudo apt-get install -y -qq libheif-examples libheif-plugin-libde265 python3-pil >/dev/null
get() { curl -fsSL --retry 3 -o "$w/$1" "$2" && echo "$3  $w/$1" | sha256sum -c --quiet -; }
get phone.heic https://raw.githubusercontent.com/drewnoakes/metadata-extractor-images/main/heic/IMG_1034.heic f40b97f76a281c56e90b502762ef66ff9d34ea61696c8350257b5dc6a8797e0d
get pug.heic https://raw.githubusercontent.com/bigcat88/pillow_heif/master/tests/images/heif_other/pug.heic 1ddce96766efbfa0f6bdf634bdab26bdeff831393df8d67f4cdc7b7a7afebc67
get example.heic https://raw.githubusercontent.com/strukturag/libheif/master/examples/example.heic 7f8b363e4936c0666a25f64f3a92fda10bd8e5453be4592530b65a55dd98f3f2
sudo mkdir -p "$r/run/pictures"; sudo cp "$w"/*.heic "$r/run/pictures/"
sudo mount --bind /dev "$r/dev"; sudo mount -t proc proc "$r/proc"
trap 'sudo umount "$r/dev" "$r/proc" || true; sudo rm -rf "$r/run/pictures" "$w"' EXIT
bad=0
for p in phone pug example; do
  sudo chroot "$r" /bin/heif-dec "/run/pictures/$p.heic" "/run/pictures/$p.png" || { echo "WRONG: $p.heic isn't read"; bad=1; continue; }
  heif-convert "$w/$p.heic" "$w/$p-theirs.png" >/dev/null; [ -f "$w/$p-theirs.png" ] || mv "$w/$p-theirs-1.png" "$w/$p-theirs.png"
  python3 - "$r/run/pictures/$p.png" "$w/$p-theirs.png" "$p" <<'PY' || bad=1
import sys
from PIL import Image, ImageChops, ImageStat
a, b = (Image.open(f).convert('RGB') for f in sys.argv[1:3])
off = sum(ImageStat.Stat(ImageChops.difference(a.resize((400, 300)), b.resize((400, 300)))).mean) / 3 if a.size == b.size else 999
print(('ok   ' if off < 6 else 'WRONG: ') + '%s.heic: %dx%d, libheif says %dx%d; %.1f of 255 apart' % (sys.argv[3], *a.size, *b.size, off))
sys.exit(off >= 6)
PY
done
# One that isn't a picture says so, and leaves nothing.
echo no | sudo tee "$r/run/pictures/no.heic" >/dev/null
sudo chroot "$r" /bin/heif-dec /run/pictures/no.heic /run/pictures/no.png 2>/dev/null && { echo "WRONG: a file that isn't a picture"; bad=1; }
[ ! -e "$r/run/pictures/no.png" ] || { echo "WRONG: it left a file"; bad=1; }
exit $bad
