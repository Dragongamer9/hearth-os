# After every part: no rule hands anything to whoever is at the PC behind 72-hearth-only-pads.rules' back. udev reads the files by name;
# 73-seat-late gives the rights. One that comes later, or that opens an input device to everybody, stops the build. Sourced by build.sh.
late="$(cd "$root/usr/lib/udev/rules.d" && for f in *.rules; do
  case "$f" in 73-seat-late.rules) continue ;; esac
  if [[ "$f" > 72-hearth-only-pads.rules ]]; then grep -HnE '^[^#]*TAG\+="uaccess"' "$f" | grep -vE 'KERNEL=="(hidraw|uinput|udmabuf|video|media|snd|card|controlC|iio)|SUBSYSTEM=="(usb|sound|video4linux|media|drm|misc|iio)"' || true; fi
  grep -HnE '^[^#]*(SUBSYSTEMS?=="input"|KERNELS?=="(event|input|mouse|js)).*MODE:?="06[0-9][4-7]"' "$f" || true
done)"
if [ -n "$late" ]; then echo "error: rules that could hand a keyboard to every program: $late"; exit 1; fi
