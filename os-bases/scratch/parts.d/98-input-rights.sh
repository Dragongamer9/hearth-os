# After every part: no rule hands anything to whoever is at the PC behind 72-hearth-only-pads.rules' back. udev reads the files by name;
# 73-seat-late gives the rights. One that comes later, or that opens an input device to everybody, stops the build. Sourced by build.sh.
# (js is a controller's older side: it only ever says a controller's buttons and sticks, and udev itself lets everybody read it.
# Everybody writing to it is wrong.)
late="$(cd "$root/usr/lib/udev/rules.d" && for f in *.rules; do
  case "$f" in 73-seat-late.rules) continue ;; esac
  if [[ "$f" > 72-hearth-only-pads.rules ]]; then grep -HnE '^[^#]*TAG\+="uaccess"' "$f" | grep -vE 'KERNEL=="(uinput|udmabuf|video|media|snd|card|controlC|iio)|SUBSYSTEM=="(usb|sound|video4linux|media|drm|misc|iio)"' || true; fi
  grep -HnE '^[^#]*(SUBSYSTEMS?=="input"|KERNELS?=="(event|input|mouse|mice|js|hidraw)).*MODE:?="0?[0-7]{2}[1-7]"' "$f" | grep -vE 'KERNEL=="js[^"]*".*MODE:?="0?[0-7]{2}[45]"' || true
done)"
# 73-seat-late itself: every line that gives rights leaves out what 72-hearth-only-pads.rules marked.
seat="$root/usr/lib/udev/rules.d/73-seat-late.rules"
if [ ! -f "$seat" ] || ! grep -qE '^[^#]*uaccess.*RUN|^[^#]*RUN.*uaccess' "$seat" || grep -E '^[^#]*RUN.*uaccess' "$seat" | grep -qv 'ENV{HEARTH_NOBODYS}!="1"'; then
  echo "error: 73-seat-late.rules could give a keyboard's rights away: $(grep -s uaccess "$seat")"; exit 1; fi
if [ -n "$late" ]; then echo "error: rules that could hand a keyboard to every program: $late"; exit 1; fi
