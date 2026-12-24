#!/bin/bash
# In Debian trixie with backports (what Hearth OS on Debian is built from): does it have what an Intel Gemini Lake
# Chromebook's speakers need (hearth-machine-fit)? The kernel's drivers, the sound processor's firmware and board files,
# and ALSA's description of the board. Run as root in debian:trixie.
set -u
sed -i 's/^Components:.*/Components: main non-free-firmware/' /etc/apt/sources.list.d/debian.sources
echo 'deb http://deb.debian.org/debian trixie-backports main non-free-firmware' > /etc/apt/sources.list.d/bpo.list
apt-get update -qq
W=$(mktemp -d); cd "$W"; chmod 755 "$W"
img=$(apt-cache depends -t trixie-backports linux-image-amd64 | grep -o 'linux-image-[0-9][^ ]*' | head -1)
apt-get download -qq "$img/trixie-backports" firmware-sof-signed/trixie-backports alsa-ucm-conf >/dev/null 2>&1 || apt-get download "$img" firmware-sof-signed alsa-ucm-conf
for d in *.deb; do dpkg-deb -x "$d" x; done
ls -1 ./*.deb
bad=0; c=$(ls x/boot/config-*)
for o in SND_SOC_SOF_GEMINILAKE SND_SOC_INTEL_SOF_DA7219_MACH SND_SOC_INTEL_SOF_RT5682_MACH I2C_HID_ACPI; do
  grep -qE "^CONFIG_$o=[my]" "$c" || { echo "::error title=Chromebook::WRONG: the kernel has no $o"; bad=1; }
done
grep -q '^CONFIG_SND_INTEL_DSP_CONFIG=m' "$c" || { echo "::error title=Chromebook::WRONG: the option file only works while snd-intel-dspcfg is a module: $(grep SND_INTEL_DSP_CONFIG "$c")"; bad=1; }
for f in 'sof/sof-glk.ri*' 'sof-tplg/sof-glk-da7219.tplg*' 'sof-tplg/sof-glk-rt5682.tplg*'; do
  ls -d x/usr/lib/firmware/intel/$f x/lib/firmware/intel/$f 2>/dev/null | grep -q . || { echo "::error title=Chromebook::WRONG: no $f"; bad=1; }
done
ucm=$(find x/usr/share/alsa/ucm2 -path '*conf.d*' -name '*glk*' -printf '%f ')
case "$ucm" in *sof-glkda7219ma*) ;; *) echo "::error title=Chromebook::WRONG: ALSA has no description of the DA7219 board ($ucm)"; bad=1 ;; esac
[ $bad = 0 ] && echo "::notice title=Chromebook::$img has the drivers, the firmware and the boards; ALSA knows: $ucm"
exit $bad
