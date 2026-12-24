#!/bin/bash
# In Debian trixie with backports (what Hearth OS on Debian is built from): does it have what an Intel Gemini Lake
# Chromebook's speakers need (hearth-machine-fit)? The kernel's drivers, the sound processor's firmware and board files,
# and ALSA's description of the board. Run as root in debian:trixie.
set -u
sed -i 's/^Components:.*/Components: main non-free-firmware/' /etc/apt/sources.list.d/debian.sources
echo 'deb http://deb.debian.org/debian trixie-backports main non-free-firmware' > /etc/apt/sources.list.d/bpo.list
apt-get update -qq
W=$(mktemp -d); cd "$W"; chmod 755 "$W"
apt-get install -y -qq --no-install-recommends kmod >/dev/null
img=$(apt-cache depends linux-image-amd64/trixie-backports | grep -o 'linux-image-[0-9][^ ]*' | head -1)
# the kernel's modules can be in the image package or one it needs (linux-modules-…)
more=$(apt-cache depends "$img" | grep -oE 'linux-(modules|base|binary)-[0-9][^ ]*' | sort -u)
for q in "$img" $more firmware-sof-signed alsa-ucm-conf; do
  apt-get -t trixie-backports download "$q" > /tmp/dl.log 2>&1 || { echo "::error title=Chromebook::couldn't get $q: $(tail -2 /tmp/dl.log | tr '\n' ' ')"; exit 1; }
done
for d in *.deb; do dpkg-deb -x "$d" x; done
ls -1 ./*.deb
bad=0
# each driver, and the option hearth-machine-fit writes
for m in snd-sof-pci-intel-apl snd-soc-sof_da7219 snd-soc-sof_rt5682 snd-intel-dspcfg i2c-hid-acpi; do
  n=$(echo "$m" | tr '_-' '??')
  f=$(find x -path '*/modules/*' -name "$n.ko*" | head -1)
  [ -n "$f" ] || { echo "::error title=Chromebook::WRONG: $img has no $m module ($(ls ./*.deb | tr '\n' ' '); $(find x -name '*.ko*' | wc -l) modules)"; bad=1; continue; }
  case "$m" in snd-intel-dspcfg) modinfo -p "$f" | grep -q '^dsp_driver:' || { echo "::error title=Chromebook::WRONG: $m has no dsp_driver option"; bad=1; } ;; esac
done
for f in 'sof/sof-glk.ri*' 'sof-tplg/sof-glk-da7219.tplg*' 'sof-tplg/sof-glk-rt5682.tplg*'; do
  ls -d x/usr/lib/firmware/intel/$f x/lib/firmware/intel/$f 2>/dev/null | grep -q . || { echo "::error title=Chromebook::WRONG: no $f"; bad=1; }
done
ucm=$(find x/usr/share/alsa/ucm2 -path '*conf.d*' -name '*glk*' -printf '%f ')
case "$ucm" in *sof-glkda7219ma*) ;; *) echo "::error title=Chromebook::WRONG: ALSA has no description of the DA7219 board ($ucm)"; bad=1 ;; esac
[ $bad = 0 ] && echo "::notice title=Chromebook::$img has the drivers, the firmware and the boards; ALSA knows: $ucm"
exit $bad
