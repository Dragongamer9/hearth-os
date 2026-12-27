#!/usr/bin/env bash
# For the virtual PCs that try Home server's mirrors on the released Hearth OS (mirror-missing-vm.sh, mirror-newdrive-vm.sh): sourced with
# IMAGE, OUT and TITLE set. Installs the image with Hearth's installer engine on $W/disk.img, with $CI/setup.py (the two drives, set up the
# way Settings asks) in it. The caller writes $CI/job.sh (run at every start) and calls ready, then start for each start.
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
REPO=$(cd "$(dirname "$0")/../.." && pwd)
W=/mnt/mirror-vm; sudo mkdir -p "$W"; sudo chown "$(id -u)" "$W"
ann() { local t=$1; shift; echo "::$t title=$TITLE::$(echo "$*" | sed -e 's/\x1b\[[0-9;]*[a-zA-Z]//g' -e 's/%/%25/g' | tr '\n' '|' | cut -c1-3500)"; }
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
plan=$(printf '{"mode":"whole","disk":"%s","user":{"name":"tester","full":"Tester","password":"hearth"},"hostname":"hearth-mirror","timezone":"UTC","edition":"peppermint","firmware":false,"signin":"auto","kargs":["console=ttyS0,115200","console=tty0","plymouth.ignore-serial-consoles"]}' "$LOOP")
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
sudo cp "$REPO/os/system_files/usr/libexec/nimbus/hearth-home-server-helper" "$CI/new-helper"
sudo tee "$CI/setup.py" >/dev/null <<'PY'
"""The two drives, set up the way Settings asks."""
import json, os, pwd, subprocess
env = dict(os.environ, PKEXEC_UID=str(pwd.getpwnam('tester').pw_uid))
def ask(*a, stdin=''):
    r = subprocess.run(['python3', '-B', '/var/lib/hearth-ci/new-helper', *a], input=stdin, capture_output=True, text=True, env=env)
    v = json.loads(r.stdout.strip().splitlines()[-1]) if r.stdout.strip() else {'said': r.stderr[-300:]}
    print('BOOT1-%s %s' % (a[0], json.dumps({k: v.get(k) for k in ('ok', 'done', 'canFormat', 'why', 'error', 'said') if v.get(k) is not None})), flush=True)
    return v
for dev, use in (('/dev/vdb', {'use': 'storage', 'label': 'Safe'}), ('/dev/vdc', {'use': 'mirror', 'target': '/var/mnt/Safe'})):
    v = ask('format-plan', dev)
    ask('format', stdin=json.dumps({'device': dev, 'token': v.get('token'), 'confirm1': True, 'confirm2': v.get('confirm'), **use}))
ask('apply', stdin=json.dumps({'alerts': {'on': True}}))
PY

ready() {
sudo tee "$DEP/etc/systemd/system/hearth-ci-boot.service" >/dev/null <<'UNIT'
[Unit]
Description=CI: a mirror's drives
After=multi-user.target
[Service]
Type=simple
ExecStart=/bin/bash /var/lib/hearth-ci/job.sh
UNIT
sudo ln -sf /etc/systemd/system/hearth-ci-boot.service "$DEP/etc/systemd/system/multi-user.target.wants/hearth-ci-boot.service"
sync; sudo umount "$M/r"; sudo losetup -d "$LOOP"

CODE=$(ls /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd 2>/dev/null | head -1)
VARS0=$(ls /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF/OVMF_VARS.fd 2>/dev/null | head -1)
cp "$VARS0" "$W/vars.fd"
kvm=""; [ -e /dev/kvm ] && kvm="-enable-kvm -cpu host"
S=$OUT/serial.log; : > "$S"
}
start() {   # NUMBER DRIVE... (DRIVE:slow is held to 15 MB a second)
  local n=$1 d i=0; shift; local more=()
  for d in "$@"; do i=$((i+1)); case "$d" in *:slow) more+=(-drive "file=${d%:slow},format=raw,if=none,id=x$i,throttling.bps-total=15000000" -device "virtio-blk-pci,drive=x$i") ;; *) more+=(-drive "file=$d,format=raw,if=none,id=x$i" -device "virtio-blk-pci,drive=x$i") ;; esac; done
  # shellcheck disable=SC2086
  timeout 900 qemu-system-x86_64 -m 6144 -smp 4 $kvm -machine q35 \
    -drive if=pflash,format=raw,readonly=on,file="$CODE" -drive if=pflash,format=raw,file="$W/vars.fd" \
    -drive file="$W/disk.img",format=raw,if=none,id=sys -device virtio-blk-pci,drive=sys,bootindex=0 "${more[@]}" -vga none -device VGA,edid=on,xres=1280,yres=800 -display none \
    -net none -serial file:"$W/serial-$n" -monitor unix:"$W/mon",server,nowait &
  local q=$! i=0; while kill -0 $q 2>/dev/null; do sleep 5; i=$((i+5)); if [ $i -eq 890 ]; then
    echo "screendump $W/s.ppm" | socat - "unix-connect:$W/mon" >/dev/null 2>&1; sleep 1; python3 -c "from PIL import Image; Image.open('$W/s.ppm').save('$OUT/stuck-$n.png')"; fi; done
  wait $q; [ $? = 124 ] && fail "start $n didn't finish in 15 minutes"
  cat "$W/serial-$n" >> "$S"
  tr -d '\r' < "$W/serial-$n" | sed -n 's/^.*HCI| //p' | tee -a "$OUT/job.txt"
}
sum() { sha256sum "$1" | cut -c1-16; }
v() { grep -a "^$1 " "$OUT/job.txt" | tail -1 | cut -d' ' -f2-; }
want() { case "$(v "$1")" in $2) ann notice "$3: $(v "$1")" ;; *) fail "$3: $1 said '$(v "$1")'" ;; esac; }
same() { [ "$1" = "$2" ] && ann notice "$3: the same to the last byte" || fail "$3: the drive was written to"; }
