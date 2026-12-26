#!/usr/bin/env bash
# How long Hearth OS on Debian takes to turn off and to restart, in a virtual PC, and what it waits for. Installed with Hearth's own installer
# (signs in by itself, Desktop Mode), then started six times:
#   1 2 6  the desktop with nothing open, turned off        3  a browser, Settings and a terminal open, turned off        4  the same, restarted
#   5      a program that ignores being asked to stop, put there on purpose: this check has to see its 90 seconds, or it can't be believed
# 1 to 4 and 6 have to be off in LIMIT_S seconds (20). Nothing here is a shell on a serial line that stays: an interactive bash ignores SIGTERM, and
# one like that made the first measurement (run 52014824985) say 91 seconds for all of Hearth OS.
#   debian-turn-off-vm.sh IMAGE OUTDIR
set -uo pipefail
IMAGE=${1:?image}; OUT=${2:?out dir}; LIMIT_S=${LIMIT_S:-20}
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd); HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../.." && pwd)
W=/mnt/turn-off; sudo mkdir -p "$W"; sudo chown "$(id -u)" "$W"
ann() { local t=$1; shift; echo "::$t title=Turning off (VM)::$(echo "$*" | sed -e 's/\x1b\[[0-9;]*[a-zA-Z]//g' -e 's/%/%25/g' | tr '\n' '|' | cut -c1-3500)"; }
FAILED=0
fail() { FAILED=1; ann error "$*"; }
sudo apt-get update -qq >/dev/null
sudo apt-get install -y -qq qemu-system-x86 ovmf btrfs-progs >/dev/null
[ -e /dev/kvm ] && sudo chmod 666 /dev/kvm
sudo skopeo copy -q "docker://$IMAGE" "oci:$W/oci:hearth" || { ann error "couldn't get $IMAGE"; exit 1; }
echo "$IMAGE" > "$W/oci.ref"; truncate -s 60G "$W/disk.img"; LOOP=$(sudo losetup -fP --show "$W/disk.img")
printf '{"mode":"whole","disk":"%s","user":{"name":"tester","full":"Tester","password":"hearth"},"hostname":"hearth-off","timezone":"UTC","edition":"peppermint","firmware":false,"signin":"auto","kargs":["hearth.mode=desktop","console=ttyS0,115200","console=tty0","plymouth.ignore-serial-consoles"]}' "$LOOP" \
  | sudo podman run --rm -i --privileged --pid=host --net=host -v /dev:/dev -v /run/udev:/run/udev -v "$REPO/os/live/src:/src:ro" -v "$W/oci:/usr/share/hearth/image:ro" \
    -v "$W/oci.ref:/usr/share/hearth/image.ref:ro" -e HEARTH_INSTALL_TEST=1 --security-opt label=disable quay.io/fedora/fedora-bootc:43 \
    sh -c 'dnf -y -q install dosfstools e2fsprogs btrfs-progs efibootmgr openssl >/dev/null 2>&1; exec /src/hearth-install run' > "$OUT/install.log" 2>&1
grep -q '^result: ' "$OUT/install.log" || { ann error "the install failed: $(grep -v '^stage: ' "$OUT/install.log" | tail -12)"; sudo losetup -d "$LOOP"; exit 1; }
sudo rm -rf "${W:?}/oci"

M=$W/m; sudo mkdir -p "$M"; sudo partx -u "$LOOP" 2>/dev/null
sudo mount -o subvol=root "${LOOP}p3" "$M" || { ann error "couldn't mount the installed system"; sudo losetup -d "$LOOP"; exit 1; }
DEP=$(sudo sh -c "ls -d $M/ostree/deploy/default/deploy/*.0 | head -1"); CI=$M/ostree/deploy/default/var/lib/hearth-ci
sudo mkdir -p "$CI" "$DEP/etc/systemd/system/graphical.target.wants"
sudo tee "$CI/job.sh" >/dev/null <<'JOB'
#!/bin/bash
# (the line is opened for each word: the sign-in prompt that starts on it hangs up whoever had it open, and in run 52018988383 nothing was heard after that)
exec > >(while IFS= read -r l; do printf 'HCI| %s\n' "$l" > /dev/ttyS0; done) 2>&1
C=/var/lib/hearth-ci; n=$(($(cat $C/n 2>/dev/null || echo 0) + 1)); echo $n > $C/n; sync
u=1000; R=/run/user/$u
[ $n = 1 ] && . /etc/os-release && echo "VERSION $PRETTY_NAME $VERSION_ID $IMAGE_VERSION"
[ $n -gt 1 ] && journalctl -b -1 --no-pager -o short-monotonic 2>/dev/null | grep -E "stop-.*timed out|with signal SIGKILL" | tail -6 | cut -c1-220 | sed "s/^/LAST-TIME /"
for i in $(seq 150); do [ -e $R/hearth-shell-up ] && break; sleep 2; done
echo "START$n desktop=$([ -e $R/hearth-shell-up ] && echo up || echo no) $(pgrep -xl 'labwc|firebox|quickshell' | tr '\n' ' ')"
sleep 40
Q=$(pgrep -u $u -x quickshell | head -1)
# Opened as the desktop opens them: in the person's own session (its group of programs), with the desktop's own surroundings
open() {
  ( echo $BASHPID > "/sys/fs/cgroup$(cut -d: -f3 /proc/$Q/cgroup)/cgroup.procs"
    mapfile -d '' -t e < /proc/$Q/environ
    exec setpriv --reuid $u --regid "$(id -g $u)" --init-groups setsid env -i "${e[@]}" "$@" >/dev/null 2>&1 </dev/null ) &
}
case $n in 3 | 4)
  open quickshell ipc -p /usr/share/nimbus/desktop/shell call settings open
  open hearth-browser
  t=; for x in hearth-terminal foot konsole xterm; do command -v $x >/dev/null && { t=$x; break; }; done; [ -n "$t" ] && open $t
  sleep 40
mapfile -d '' -t e < /proc/$Q/environ
  w=$(cd /; setpriv --reuid $u --regid "$(id -g $u)" --init-groups env -i "${e[@]}" quickshell ipc -p /usr/share/nimbus/desktop/shell call winlist state 2>&1 | tail -c 900 | tr '\n' ' ')
  echo "OPEN$n browser=$(pgrep -u $u -c firefox) terminal=$t shells=$(pgrep -u $u -x bash | wc -l) windows=$(echo "$w" | grep -o '"title": *"[^"]*"' | cut -d'"' -f4 | tr '\n' ',') $(echo "$w" | grep -q title || echo "($w)")" ;;
5)
  systemd-run --quiet --unit=hearth-ci-stubborn python3 -c 'import signal,time
signal.signal(signal.SIGTERM, signal.SIG_IGN)
while True: time.sleep(9)'
  sleep 2; echo "STUBBORN $(systemctl is-active hearth-ci-stubborn) $(systemctl show -p TimeoutStopUSec --value hearth-ci-stubborn)" ;;
esac
systemctl --failed --no-legend --plain | awk '{print $1}' | tr '\n' ' ' | sed "s/^/FAILED$n /"; echo
# systemd says on the serial line what it stops, as it stops it
echo on > /proc/sys/kernel/printk_devkmsg; dmesg -n 8; systemctl log-target kmsg; systemctl log-level info; sync
printf '\nHCI| TURN-OFF %s\n' "$n" > /dev/ttyS0
[ $n = 4 ] && exec systemctl --no-block reboot
exec systemctl --no-block poweroff
JOB
sudo tee "$DEP/etc/systemd/system/hearth-ci-off.service" >/dev/null <<'UNIT'
[Unit]
Description=CI: turning off
After=graphical.target
[Service]
Type=simple
ExecStart=/bin/bash /var/lib/hearth-ci/job.sh
UNIT
sudo ln -sf /etc/systemd/system/hearth-ci-off.service "$DEP/etc/systemd/system/graphical.target.wants/hearth-ci-off.service"
sync; sudo umount "$M"; sudo losetup -d "$LOOP"

cp "$(ls /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd 2>/dev/null | head -1)" "$W/vars.fd"
CODE=$(ls /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd 2>/dev/null | head -1)
kvm=""; [ -e /dev/kvm ] && kvm="-enable-kvm -cpu host"
what=("" "nothing open (the first start)" "nothing open" "a browser, Settings and a terminal open" "the same open, restarted" "with a program that won't stop, on purpose" "nothing open, again")
for n in 1 2 3 4 5 6; do
  # shellcheck disable=SC2086
  r=$(python3 "$HERE/turn-off-watch.py" "$OUT/start$n.log" 900 qemu-system-x86_64 -m 6144 -smp 4 $kvm -machine q35 -no-reboot \
    -drive if=pflash,format=raw,readonly=on,file="$CODE" -drive if=pflash,format=raw,file="$W/vars.fd" -drive file="$W/disk.img",format=raw,if=virtio \
    -vga none -device VGA,edid=on,xres=1280,yres=800 -display none -nic user,model=virtio-net-pci -monitor none -serial stdio)
  took=$(echo "$r" | python3 -c 'import json,sys; print(json.load(sys.stdin)["took"] or 0)')
  said=$(sed -n 's/^.*HCI| //p' "$OUT/start$n.log" | grep -E "^(VERSION|START|OPEN|STUBBORN|FAILED|LAST-TIME)")
  echo "start $n: ${what[$n]}: $took s · $r"; echo "$said"
  if [ "$took" = 0 ]; then fail "start $n (${what[$n]}): it never got to turning off, or never ended: $r | $said"; continue; fi
  echo "$said" | grep -q "START$n desktop=up" || fail "start $n: the desktop wasn't up, so this isn't what a person has: $said"
  ann notice "start $n, ${what[$n]}: $took s · longest quiet $r | $said"
  slow=$(python3 -c 'import sys; print(int(float(sys.argv[1]) >= float(sys.argv[2])))' "$took" "$([ $n = 5 ] && echo 80 || echo "$LIMIT_S")")
  if [ $n = 5 ]; then [ "$slow" = 1 ] || fail "start 5: a program that ignores SIGTERM didn't show as slow ($took s), so the other numbers can't be believed"
  else [ "$slow" = 0 ] || fail "start $n, ${what[$n]}: $took s to turn off, more than $LIMIT_S: $r"; fi
  case $n in 3 | 4) echo "$said" | grep "^OPEN$n " | grep -v 'browser=0' | grep 'Settings' | grep -qv 'shells=0' || fail "start $n: the programs weren't all open: $said" ;; esac
done
exit $FAILED
