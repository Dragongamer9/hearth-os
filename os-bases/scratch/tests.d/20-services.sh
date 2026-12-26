#!/usr/bin/env bash
# The services across a restart, from a disk: what you chose, and the Wi-Fi you joined, are there the next time.
#   20-services.sh OUT
set -uo pipefail
out="$1"; s="$(cd "$(dirname "$0")/.." && pwd)"
"$s/disk.sh" "$out" services.img 'good=a' empty 'hearth.test.parts=1 hearth.test.services=kept' || exit 1
[ ! -e /dev/kvm ] || [ -w /dev/kvm ] || sudo chmod 666 /dev/kvm; accel=(); [ -w /dev/kvm ] && accel=(-enable-kvm -cpu host)
vars="$(mktemp)"; cp /usr/share/OVMF/OVMF_VARS_4M.fd "$vars"
for n in 1 2; do
  timeout 900 qemu-system-x86_64 "${accel[@]}" -m 4096 -smp 2 -nographic -no-reboot \
    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file="$vars" \
    -drive file=services.img,format=raw,if=virtio -nic user,model=virtio-net-pci > "services-$n.log" 2>&1
  tr -d '\r' < "services-$n.log" | grep -a '21-services-kept' | cut -c1-300
  grep -aq "SERVICES-STAGE-$n" "services-$n.log" || { echo "start $n: not right"; tr -d '\r' < "services-$n.log" | tail -15; exit 1; }
done
rm -f services.img
echo "names, time, language, the firewall and Wi-Fi were kept across a restart"
