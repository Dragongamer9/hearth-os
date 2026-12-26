#!/usr/bin/env bash
# The same numbers on the released Debian edition or on Hearth from scratch, in the same virtual PC (os-bases/scratch/session/same_numbers.py).
#   scratch-same-numbers.sh debian IMAGE | scratch OUT
set -uo pipefail
kind=${1:?}; from=${2:?}; repo=$(cd "$(dirname "$0")/../.." && pwd); s=$repo/os-bases/scratch; W=/mnt/numbers; P=hearthtest
sudo mkdir -p "$W"; sudo chown "$(id -u)" "$W"
sudo apt-get update -qq >/dev/null; sudo apt-get install -y -qq qemu-system-x86 ovmf socat netpbm tesseract-ocr btrfs-progs >/dev/null
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1; do
  sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null; sudo udevadm settle 2>/dev/null; sudo chmod 666 /dev/dri/* /dev/kvm 2>/dev/null
[ -e /dev/dri/renderD128 ] || { echo "WRONG: no render node on this machine"; exit 1; }
if [ "$kind" = debian ]; then
  # Installed with Hearth's own installer, as boot-good-vm.sh does.
  packed=$(sudo skopeo inspect --raw "docker://$from" | python3 -c 'import json,sys; print(sum(l["size"] for l in json.load(sys.stdin)["layers"]) >> 20)'); echo "DOWNLOAD $packed MB"
  sudo skopeo copy -q "docker://$from" "oci:$W/oci:hearth" || { echo "WRONG: couldn't get $from"; exit 1; }
  echo "$from" > "$W/oci.ref"; truncate -s 60G "$W/disk.img"; loop=$(sudo losetup -fP --show "$W/disk.img")
  printf '{"mode":"whole","disk":"%s","user":{"name":"tester","full":"Tester","password":"%s"},"hostname":"hearth-numbers","timezone":"UTC","edition":"peppermint","firmware":false,"signin":"auto","kargs":["hearth.mode=desktop"]}' "$loop" "$P" \
    | sudo podman run --rm -i --privileged --pid=host --net=host -v /dev:/dev -v /run/udev:/run/udev -v "$repo/os/live/src:/src:ro" -v "$W/oci:/usr/share/hearth/image:ro" \
      -v "$W/oci.ref:/usr/share/hearth/image.ref:ro" -e HEARTH_INSTALL_TEST=1 --security-opt label=disable quay.io/fedora/fedora-bootc:43 \
      sh -c 'dnf -y -q install dosfstools e2fsprogs btrfs-progs efibootmgr openssl >/dev/null 2>&1; exec /src/hearth-install run' > "$W/install.log" 2>&1
  grep -q '^result: ' "$W/install.log" || { grep -v '^stage: ' "$W/install.log" | tail -15; echo "WRONG: the install failed"; sudo losetup -d "$loop"; exit 1; }
  sudo rm -rf "${W:?}/oci"; sudo mkdir -p "$W/m"; sudo partx -u "$loop" 2>/dev/null
  sudo mount -o subvol=root "${loop}p3" "$W/m" || { echo "WRONG: couldn't open the installed system"; exit 1; }
  dep=$(sudo sh -c "ls -d $W/m/ostree/deploy/default/deploy/*.0 | head -1"); sudo grep -h '^\(PRETTY_NAME\|VERSION\)=' "$dep/usr/lib/os-release"
  # The test's own line in, as Hearth from scratch has one (hearth.test.shell): a shell on the second serial port, used by nothing else.
  # (Ended at once when the PC turns off: a shell like this one takes no notice of being asked, and turning off waited 90 seconds for it.)
  sudo mkdir -p "$dep/etc/systemd/system/multi-user.target.wants"
  printf '%s\n' '[Unit]' 'Description=The test line' '[Service]' 'ExecStart=/bin/bash --noprofile --norc' 'StandardInput=tty' 'StandardOutput=tty' 'StandardError=tty' 'TTYPath=/dev/ttyS1' 'Restart=always' 'RestartSec=1' 'KillSignal=SIGKILL' \
    | sudo tee "$dep/etc/systemd/system/hearth-ci-line.service" >/dev/null
  sudo ln -sf /etc/systemd/system/hearth-ci-line.service "$dep/etc/systemd/system/multi-user.target.wants/hearth-ci-line.service"
  sync; sudo umount "$W/m"; sudo losetup -d "$loop"
else
  out=$(realpath "$from")
  DATA_MIB=12288 HEARTH_REAL=1 "$s/disk.sh" "$out" "$W/disk.img" 'good=a' empty 'hearth.test.shell=ttyS1 hearth.mode=desktop' >/dev/null || { echo "WRONG: the disk couldn't be made"; exit 1; }
  mdel -i "$W/disk.img@@1M" ::/hearth/installer        # (installed, not the stick)
  packed=$(($(stat -c %s "$out/system-real.sqfs") >> 20)); echo "DOWNLOAD $packed MB"
fi
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$W/vars"
timeout 5400 python3 "$s/session/same_numbers.py" "$W/disk.img" "$W/vars" "$kind" "$P" "$packed"
