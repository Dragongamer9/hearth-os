#!/usr/bin/env bash
# Firmware for real PCs, only what firmware.list names, into the system's /lib/firmware: kernel.org's linux-firmware, the SOF
# project's sound firmware, the Wi-Fi countries' list; and the processors' own fixes (microcode) as OUT/ucode.img, which the
# kernel reads before anything else (an uncompressed start-up image: hearth-boot and disk.sh hand it over). Everything
# fetched is checked against its checksum. Kept in OUT between builds.
#   firmware.sh OUT ROOT_FIRMWARE_DIR
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$1"; dest="$2"
get() { awk -v k="$1" -v f="$2" '$1==k{print $f; exit}' "$here/firmware.list"; }
ver="$(get version 2)"
stamp="$(cat "$here/firmware.list" "$here/firmware.sh" "$here/devices/firmware-pick.py" "$out/kernel-version" | sha256sum | cut -c1-10)"
keep="$out/firmware-$ver-$stamp"
fetch() { # url sha256 file
  curl -fsSL --retry 3 -o "$3" "$1"
  echo "$2  $3" | sha256sum -c - >/dev/null || { echo "::error title=Firmware::$1 isn't what was recorded"; exit 1; }
}
if [ ! -d "$keep" ] || [ ! -s "$out/ucode.img" ]; then
  rm -rf "$out"/firmware-*
  work="$out/firmware-work"; mkdir -p "$work/own"; cd "$work"
  fetch "https://cdn.kernel.org/pub/linux/kernel/firmware/linux-firmware-$ver.tar.xz" "$(get version 3)" "linux-firmware-$ver.tar.xz"
  tar xf "linux-firmware-$ver.tar.xz"; rm "linux-firmware-$ver.tar.xz"
  v="$(get sof-bin 2)"; fetch "https://github.com/thesofproject/sof-bin/releases/download/v$v/sof-bin-$v.tar.gz" "$(get sof-bin 3)" sof.tgz
  v="$(get wireless-regdb 2)"; fetch "https://cdn.kernel.org/pub/software/network/wireless-regdb/wireless-regdb-$v.tar.xz" "$(get wireless-regdb 3)" regdb.txz
  v="$(get intel-ucode 2)"; fetch "https://github.com/intel/Intel-Linux-Processor-Microcode-Data-Files/archive/refs/tags/microcode-$v.tar.gz" "$(get intel-ucode 3)" ucode.tgz
  v="$(get alsa-ucm-conf 2)"; fetch "https://github.com/alsa-project/alsa-ucm-conf/archive/refs/tags/v$v.tar.gz" "$(get alsa-ucm-conf 3)" ucm.tgz
  v="$(get alsa-ucm-cros 2)"; fetch "https://github.com/WeirdTreeThing/alsa-ucm-conf-cros/archive/$v.tar.gz" "$(get alsa-ucm-cros 3)" cros.tgz
  for a in sof regdb ucode ucm cros; do mkdir -p "x-$a"; tar xf $a.t?z -C "x-$a" --strip-components=1; done
  # What this kernel's drivers ask for by name, so that of Intel's Wi-Fi only the versions it can use are carried.
  find "$out/modules" -name 'iwl*.ko*' -print0 | xargs -0 -r -n1 modinfo -F firmware 2>/dev/null | sort -u > asked || true
  python3 -I "$here/devices/firmware-pick.py" "$work/linux-firmware-$ver" "$here/firmware.list" "$keep.part" asked
  # Sound firmware and its wiring (topologies), under intel/ as the kernel looks for them.
  mkdir -p "$keep.part/intel"
  for d in x-sof/sof*; do [ -d "$d" ] && cp -a "$d" "$keep.part/intel/"; done
  cp x-regdb/regulatory.db x-regdb/regulatory.db.p7s "$keep.part/"
  # Packed (xz with crc32, as the kernel's firmware loader reads it): name.xz; links to a file too, links to a folder stay.
  # Two stay as they are: the Wi-Fi list and its signature are read before the unpacker may be there.
  find "$keep.part" -type f ! -name 'regulatory.db*' -print0 | xargs -0 -r -P"$(nproc)" -n 16 xz -C crc32 -6
  find "$keep.part" -type l | while read -r l; do
    [ -d "$l" ] || { t="$(readlink "$l")"; rm "$l"; ln -s "$t.xz" "$l.xz"; }
  done
  find "$keep.part" -xtype l -print -delete | sed "s,^$keep.part/,left out a link to nothing: ," | head -20
  mkdir -p "$keep.part/.ucm"; cp -a x-ucm/ucm2 "$keep.part/.ucm/"; cp x-ucm/LICENSE "$keep.part/.ucm/" 2>/dev/null || true
  # Chromebooks' own: what ALSA doesn't have, and a Gemini Lake one's microphones, which are two, not four.
  cp -a x-cros/ucm2/. "$keep.part/.ucm/ucm2/"; cp x-cros/LICENSE "$keep.part/.ucm/ucm2/LICENSE.cros"
  rm -rf "$keep.part/.ucm/ucm2/conf.d/sof-glkda7219ma"; cp -a x-cros/overrides/sof-glkda7219ma "$keep.part/.ucm/ucm2/conf.d/"
  # The processors' fixes, the way the kernel looks for them in the first start-up image. Intel's for servers are left out.
  m="$work/early/kernel/x86/microcode"; mkdir -p "$m"
  for f in x-ucode/intel-ucode/*; do
    case "$(basename "$f")" in 06-2d-*|06-2e-*|06-2f-*|06-3e-*|06-3f-*|06-4f-*|06-55-*|06-56-*|06-6a-*|06-6c-*|06-8f-*|06-ad-*|06-ae-*|06-af-*|06-cf-*) ;; *) cat "$f" >> "$m/GenuineIntel.bin" ;; esac
  done
  cat "linux-firmware-$ver"/amd-ucode/microcode_amd*.bin > "$m/AuthenticAMD.bin"
  (cd "$work/early" && find . | sort | cpio -o -H newc --quiet) > "$out/ucode.img"
  mv "$keep.part" "$keep"
  cd "$out"; rm -rf "$work"
fi
mkdir -p "$dest"
cp -a "$keep"/. "$dest/"
# The sound cards' wiring goes where ALSA reads it.
root="$(cd "$dest/../.." && pwd)"
mkdir -p "$root/usr/share/alsa" && rm -rf "$root/usr/share/alsa/ucm2" && mv "$dest/.ucm/ucm2" "$root/usr/share/alsa/ucm2" && rm -rf "$dest/.ucm"
# A Gemini Lake Chromebook's speakers (the first real PC, an HP BLOOGUARD): each file its driver asks for, by name.
for f in intel/sof/community/sof-glk.ri intel/sof-tplg/sof-glk-da7219.tplg intel/sof-tplg/sof-glk-rt5682.tplg; do
  [ -s "$dest/$f.xz" ] || { echo "::error title=Firmware::$f is missing"; exit 1; }
done
for f in sof-glkda7219ma sof-glkrt5682ma; do
  [ -s "$root/usr/share/alsa/ucm2/conf.d/$f/$f.conf" ] || { echo "::error title=Firmware::the sound profile $f is missing"; exit 1; }
done
echo "::notice title=Firmware::linux-firmware $ver and SOF $(get sof-bin 2): $(find "$dest" -type f | wc -l) files, $(du -sh "$dest" | cut -f1) (biggest: $(du -s --block-size=M "$dest"/* | sort -rn | head -8 | awk '{n=split($2,a,"/"); printf "%s %s, ", a[n], $1}')); processors' fixes $(du -h "$out/ucode.img" | cut -f1)"
