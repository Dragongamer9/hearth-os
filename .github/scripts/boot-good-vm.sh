#!/usr/bin/env bash
# The Store's Boot checks part on the Hearth OS people have, in a virtual PC (red flag 2: anything about starting the PC
# is shown working there first). The released image is installed with Hearth's installer engine and started four times:
#   1 nothing of ours: a program called firebox up for a minute is NOT seen as up (the bug). Then the part's package goes
#     in the way the Store does it (hearth-admin deb-install), and this same start counts as good.
#   2 a restart: the service starts by itself and the start counts as good; nothing failed because of it.
#   3 a restart without Firebox: the start is NOT counted as good (the fallback still does its job).
#   4 a restart with the sign-in screen and Game Mode as they are: still signs in, and counts as good as before.
# The count is GRUB's own (hearth_tries in grubenv), set to 1 before each.
#   boot-good-vm.sh IMAGE DEB OUTDIR
set -uo pipefail
IMAGE=${1:?image}; DEB=${2:?deb}; OUT=${3:?out dir}
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
REPO=$(cd "$(dirname "$0")/../.." && pwd)
W=/mnt/boot-good; sudo mkdir -p "$W"; sudo chown "$(id -u)" "$W"
ann() { local t=$1; shift; echo "::$t title=Boot checks (VM)::$(echo "$*" | sed -e 's/\x1b\[[0-9;]*[a-zA-Z]//g' -e 's/%/%25/g' | tr '\n' '|' | cut -c1-3500)"; }
FAILED=0
fail() { FAILED=1; ann error "$*"; }
sudo apt-get update -qq >/dev/null
sudo apt-get install -y -qq qemu-system-x86 ovmf socat python3-pil btrfs-progs >/dev/null
[ -e /dev/kvm ] && sudo chmod 666 /dev/kvm

sudo skopeo copy -q "containers-storage:$IMAGE" "oci:$W/oci:hearth" || { ann error "couldn't export $IMAGE"; exit 1; }
sudo podman rmi -f "$IMAGE" >/dev/null 2>&1 || true
echo ghcr.io/dragongamer9/hearth-peppermint:testing > "$W/oci.ref"
truncate -s 80G "$W/disk.img"
LOOP=$(sudo losetup -fP --show "$W/disk.img")
plan=$(printf '{"mode":"whole","disk":"%s","user":{"name":"tester","full":"Tester","password":"hearth"},"hostname":"hearth-boot","timezone":"UTC","edition":"peppermint","firmware":false,"signin":"auto","kargs":["console=ttyS0,115200","console=tty0","plymouth.ignore-serial-consoles"]}' "$LOOP")
echo "$plan" | sudo podman run --rm -i --privileged --pid=host --net=host -v /dev:/dev -v /run/udev:/run/udev \
  -v "$REPO/os/live/src:/src:ro" -v "$W/oci:/usr/share/hearth/image:ro" -v "$W/oci.ref:/usr/share/hearth/image.ref:ro" \
  -e HEARTH_INSTALL_TEST=1 --security-opt label=disable quay.io/fedora/fedora-bootc:43 \
  sh -c 'dnf -y -q install dosfstools e2fsprogs btrfs-progs efibootmgr openssl >/dev/null 2>&1; exec /src/hearth-install run' 2>&1 | tee "$OUT/install.log" | grep -v '^stage: ' | tail -8
grep -q '^result: ' "$OUT/install.log" || { ann error "the install failed: $(grep -v '^stage: ' "$OUT/install.log" | tail -12)"; sudo losetup -d "$LOOP"; exit 1; }
rm -rf "$W/oci"

M=$W/m; sudo mkdir -p "$M/r"
sudo partx -u "$LOOP" 2>/dev/null
sudo mount -o subvol=root "${LOOP}p3" "$M/r" || { ann error "couldn't mount the installed system"; sudo losetup -d "$LOOP"; exit 1; }
DEP=$(sudo sh -c "ls -d $M/r/ostree/deploy/default/deploy/*.0 | head -1")
CI=$M/r/ostree/deploy/default/var/lib/hearth-ci
sudo mkdir -p "$CI" "$DEP/etc/systemd/system/multi-user.target.wants"
sudo cp "$DEB" "$CI/boot-checks.deb"
sudo tee "$CI/tries.py" >/dev/null <<'PY'
import importlib.machinery, importlib.util, os, sys
l = importlib.machinery.SourceFileLoader('g', '/usr/libexec/nimbus/hearth-boot-guard')
g = importlib.util.module_from_spec(importlib.util.spec_from_loader('g', l)); l.exec_module(g)
d = g.grub_dir(); p = os.path.join(d, 'grubenv')
if len(sys.argv) > 1:
    with g.Writable(d):
        g.write_env(p, {'hearth_tries': sys.argv[1]})
print(g.read_env(p).get('hearth_tries', 'none'))
PY
sudo tee "$CI/job.sh" >/dev/null <<'JOB'
#!/bin/bash
C=/var/lib/hearth-ci
exec > >(sed -u 's/^/HCI| /' > /dev/ttyS0) 2>&1
tries() { python3 -B $C/tries.py "$@" 2>&1 | tail -1; }
n=$(( $(cat $C/n 2>/dev/null || echo 0) + 1 )); echo $n > $C/n; sync
S=hearth-boot-good-firebox.service
stand_in() { cp /usr/bin/sleep $C/firebox; chmod 755 $C/firebox; $C/firebox 900 & sleep 1; }
echo "BOOT$n-start tries=$(tries) known=$(pgrep -x 'gamescope|gamescope-wl|labwc|cage|sddm-greeter.*' | wc -l) version=$(. /etc/os-release; echo "$VERSION")"
case $n in
1)
  stand_in; echo "BOOT1-set $(tries 1)"; sleep 80; echo "BOOT1-before tries=$(tries)"
  PKEXEC_UID=$(id -u tester) /usr/libexec/nimbus/hearth-admin deb-install $C/boot-checks.deb 2>&1 | tail -4 | sed 's/^/BOOT1-install /'
  echo "BOOT1-status $(cat /var/lib/hearth/boot-checks/status.json)"
  echo "BOOT1-unit $(systemctl is-enabled $S 2>&1) $(systemctl is-active $S 2>&1) $(systemd-analyze verify /etc/systemd/system/$S 2>&1 | head -3 | tr '\n' ' ')"
  sleep 80; echo "BOOT1-after tries=$(tries) $(systemctl show -p Result --value $S)"
  echo "BOOT1-set $(tries 1)"; sync; systemctl reboot ;;
2)
  stand_in; tries 1 >/dev/null; sleep 100
  echo "BOOT2-after tries=$(tries) $(systemctl show -p Result --value $S)"
  echo "BOOT2-failed $(systemctl --failed --no-legend --plain | awk '{print $1}' | tr '\n' ' ')"
  journalctl -b -u $S --no-pager -o cat | tail -5 | sed 's/^/BOOT2-log /'
  tries 1 >/dev/null; sync; systemctl reboot ;;
3)
  tries 1 >/dev/null; sleep 100
  echo "BOOT3-after tries=$(tries) $(systemctl is-active $S)"
  for u in display-manager sddm hearth-greetd greetd nimbus-autologin; do rm -f /etc/systemd/system/$u.service; done
  [ -e $C/dm ] && cp -a $C/dm /etc/systemd/system/display-manager.service
  tries 1 >/dev/null; sync; systemctl reboot ;;
4)
  tries 1 >/dev/null; for i in $(seq 90); do loginctl list-sessions --no-legend 2>/dev/null | grep -q ' tester ' && break; sleep 2; done
  sleep 100
  echo "BOOT4-session $(loginctl list-sessions --no-legend | grep ' tester ' | head -1 | tr -s ' ')"
  echo "BOOT4-up $(ps -eo comm | grep -xE 'gamescope|gamescope-wl|labwc|cage|firebox' | sort -u | tr '\n' ' ')"
  echo "BOOT4-after tries=$(tries)"
  echo "BOOT4-failed $(systemctl --failed --no-legend --plain | awk '{print $1}' | tr '\n' ' ')"
  echo ALL-DONE; sleep 2; systemctl poweroff ;;
esac
JOB
sudo chmod 755 "$CI/job.sh"
sudo tee "$DEP/etc/systemd/system/hearth-ci-boot.service" >/dev/null <<'UNIT'
[Unit]
Description=CI: Boot checks
After=multi-user.target
[Service]
Type=simple
ExecStart=/bin/bash /var/lib/hearth-ci/job.sh
UNIT
sudo ln -sf /etc/systemd/system/hearth-ci-boot.service "$DEP/etc/systemd/system/multi-user.target.wants/hearth-ci-boot.service"
# Starts 1 to 3 have no sign-in screen and no session: only the stand-in is there. The link is kept for start 4.
[ -L "$DEP/etc/systemd/system/display-manager.service" ] && sudo cp -a "$DEP/etc/systemd/system/display-manager.service" "$CI/dm"
sudo ln -sfn /dev/null "$DEP/etc/systemd/system/display-manager.service"
for u in sddm hearth-greetd greetd nimbus-autologin; do sudo ln -sfn /dev/null "$DEP/etc/systemd/system/$u.service"; done
sync; sudo umount "$M/r"; sudo losetup -d "$LOOP"

CODE=$(ls /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd 2>/dev/null | head -1)
VARS0=$(ls /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd 2>/dev/null | head -1)
cp "$VARS0" "$W/vars.fd"
kvm=""; [ -e /dev/kvm ] && kvm="-enable-kvm -cpu host"
S=$OUT/serial.log
# shellcheck disable=SC2086
qemu-system-x86_64 -m 6144 -smp 4 $kvm -machine q35 \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" -drive if=pflash,format=raw,file="$W/vars.fd" \
  -drive file="$W/disk.img",format=raw,if=virtio -vga none -device VGA,edid=on,xres=1280,yres=800 -display none \
  -net none -serial file:"$S" -monitor unix:"$W/mon",server,nowait &
q=$!; t0=$(date +%s)
while kill -0 $q 2>/dev/null; do
  sleep 5
  if [ $(( $(date +%s) - t0 )) -gt 2700 ]; then
    echo "screendump $W/s.ppm" | socat - "unix-connect:$W/mon" >/dev/null 2>&1; sleep 1
    python3 -c "from PIL import Image; Image.open('$W/s.ppm').save('$OUT/stuck.png')" 2>/dev/null
    fail "the virtual PC didn't finish in 45 minutes"; kill $q; break
  fi
done
wait $q 2>/dev/null
tr -d '\r' < "$S" | sed -n 's/^.*HCI| //p' > "$OUT/job.txt"
cat "$OUT/job.txt"
v() { grep -a "^$1 " "$OUT/job.txt" | tail -1 | cut -d' ' -f2-; }
want() { case "$(v "$1")" in $2) ann notice "$3: $(v "$1")" ;; *) fail "$3: $1 said '$(v "$1")'" ;; esac; }
want BOOT1-before 'tries=1*' "start 1, without the part: Firebox isn't seen as up (the bug)"
want BOOT1-status '*"state": "on"*' "the package installs"
want BOOT1-after 'tries=0 success*' "start 1, with it: counts as good"
want BOOT2-after 'tries=0 success*' "start 2: counts as good by itself"
want BOOT3-after 'tries=1 *' "start 3, no Firebox: not counted as good, the fallback still works"
want BOOT4-session '* tester *' "start 4: signs in as before"
want BOOT4-after 'tries=0*' "start 4: counts as good as before"
case " $(v BOOT2-failed) $(v BOOT4-failed) " in *hearth-boot-good-firebox*) fail "the service failed" ;; esac
grep -q '^ALL-DONE' "$OUT/job.txt" || fail "it didn't get through all four starts"
exit $FAILED
