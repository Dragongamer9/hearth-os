# A project's license, kept with what's made of it (/usr/share/licenses/NAME). Sourced in its unpacked source by a recipe or its patch.
mkdir -p "$sys/usr/share/licenses/$name"
for f in COPYING* LICENSE* LICENCE* *-license.txt copyright; do [ -f "$f" ] && cp "$f" "$sys/usr/share/licenses/$name/"; done
[ -n "$(ls "$sys/usr/share/licenses/$name")" ] || { echo "error: $name says no license"; exit 1; }
