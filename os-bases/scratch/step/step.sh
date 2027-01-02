#!/usr/bin/env bash
# The one file that starts Brackhorn's setup without a USB stick (src/main.rs): kernel, microcode, first program and the stick's frame in one.
#   step.sh STICK.img SYSTEM.sqfs OUT.efi [MORE_FOR_THE_START_LINE]      needs cargo's musl target, systemd-ukify and systemd-boot-efi
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; img="$(realpath "$1")"; system="$(realpath "$2")"; out="$3"; more="${4:-}"
t="$(mktemp -d)"; trap 'rm -rf "${t:?}"' EXIT
cargo build --release --manifest-path "$here/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "${TARGET_DIR:-$t/target}"
mkdir "$t/i"; cp "${TARGET_DIR:-$t/target}/x86_64-unknown-linux-musl/release/brackhorn-step" "$t/i/init"
python3 "$here/frame.py" "$img" "$system" "$t/i/frame" "$t/i/system.json"
(cd "$t/i" && printf 'init\nframe\nsystem.json\n' | cpio -o -H newc --quiet -R 0:0) > "$t/initrd"
at="$(sfdisk -J "$img" | python3 -c 'import json,sys; t=json.load(sys.stdin)["partitiontable"]; print(next(p for p in t["partitions"] if p["name"]=="HEARTH-ESP")["start"] * 512)')"
for f in linux.efi ucode.img cmdline; do mcopy -n -i "$img@@$at" "::/hearth/a/$f" "$t/$f" 2>/dev/null || [ $f = ucode.img ]; done
# The stick's own start line, without where its system is (this program finds that), and with what the start menu adds for its installer.
line="$(tr -d '\n' < "$t/cmdline" | sed -E 's/(^| )(root=[^ ]*|rootfstype=[^ ]*|rootwait|ip=dhcp|init=[^ ]*)//g') hearth.slot=a hearth.entry=a hearth.stick=1 hearth.step=1 $more"
ukify build --linux "$t/linux.efi" $([ ! -s "$t/ucode.img" ] || echo --initrd "$t/ucode.img") --initrd "$t/initrd" --cmdline "$line" --os-release 'ID=brackhorn
NAME=Brackhorn
PRETTY_NAME="Brackhorn setup"' --output "$out" >/dev/null
echo "the setup's start: $(du -m "$out" | cut -f1) MB ($line)"
