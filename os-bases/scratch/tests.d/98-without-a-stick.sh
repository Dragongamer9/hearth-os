#!/usr/bin/env bash
# A PC with Hearth OS on Debian becomes Brackhorn without a USB stick (step/, init/src/moving/memory.rs): what was downloaded is made ready on Debian, the
# PC starts it once, in memory, and Brackhorn goes beside Debian as from a stick. Whatever goes wrong, Debian starts again with every file as it was: a
# damaged download, too little memory, the power cut at any moment.   98-without-a-stick.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
command -v ukify >/dev/null || sudo apt-get install -y -qq systemd-ukify systemd-boot-efi >/dev/null
little_system; sys="$w/little.sqfs"
SYSTEM="$sys" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'loglevel=6'
TARGET_DIR="$w/step-target" "$here/step/step.sh" "$w/stick.img" "$sys" "$w/start.efi" 'hearth.test.run=/dev/vdb'; rm -f "${w:?}/stick.img"
big=$(($(stat -c %s "$sys") / 1048576 + 3400)); [ $big -ge 4096 ] || big=4096; export MEM=$big
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
table() { sfdisk -d "$1" | grep -v '^device' | sed "s#$1##"; }
table "$pc" > "$w/table.before"
steps nothing < <(echo true)
debian_starts deb0 "$pc" "$v"

# ---- the download, as Hearth OS leaves it
var=root/ostree/deploy/default/var
in_debian() { local l; l="$(sudo losetup -fP --show "$pc")"; mkdir -p "$w/at"; sudo mount -o subvolid=5 "${l}p3" "$w/at"; sudo m="$w/at/$var" w="$w" sys="$sys" bash -ec "$1"; sudo umount "$w/at"; sudo losetup -d "$l"; }
in_debian 'mkdir -p $m/lib/brackhorn-setup; cd $m/lib/brackhorn-setup; cp $w/start.efi .; split -b 300M -d -a1 $sys system.sqfs.'
n=$((($(stat -c %s "$sys") + 314572799) / 314572800))
files="$(python3 -c "import json; print(json.dumps({'files': ['system.sqfs.%d' % i for i in range($n)], 'kargs': ['console=ttyS0', 'hearth.test=1', 'hearth.test.run=/dev/vdb']}))")"
V='mkdir -p /var; mount -o bind /m/ostree/deploy/default/var /var || exit 1; D=/var/lib/brackhorn-setup'
steps ready < <(echo "$V; echo '$files' > /run/f; hearth-move ready \$D < /run/f || exit 1; hearth-move asked; hearth-move list; echo IS-READY; umount /var")
steps asked < <(echo "$V; hearth-move asked; echo IS-ASKED; umount /var")
steps unready < <(echo "$V; hearth-move unready; hearth-move asked; hearth-move list | grep -i setup && exit 1; echo IS-UNREADY; umount /var")
# (the same steps are there for the setup's own start and for Debian's, whichever comes: Debian's has busybox only)
steps both < <(cat <<'S'
if grep -q hearth.step=1 /proc/cmdline; then
  echo "RUNS-FROM $(grep ' / ' /proc/self/mounts | head -1)"; grep -q '^/dev/loop[0-9]*p2 / ' /proc/self/mounts || { echo "NOT RIGHT: it doesn't run from memory"; exit 1; }
  hearth-move step || exit 1; echo MOVED
elif [ -b /dev/vda3 ] && [ -d /h ]; then
  mkdir -p /var; mount -o bind /m/ostree/deploy/default/var /var; hearth-move asked; echo IS-ASKED; umount /var
else hearth-move status; cat /home/sam/Documents/letter; echo NEW-IS-UP; fi
S
)
ready() { debian_starts "$1" "$pc" "$v" ready; has "$1" IS-READY; has "$1" '"ready":true'; }
setup() { MEM="${2:-$big}" start_it "$1" "$pc" both "$v"; }

# ---- too little memory: it's said on Debian, before anything is written
steps refused < <(echo "$V; echo '$files' > /run/f; hearth-move ready \$D < /run/f && exit 1; hearth-move asked; umount /var; echo WAS-REFUSED")
MEM=1500 debian_starts small "$pc" "$v" refused; has small WAS-REFUSED; has small "of memory and this way needs"

# ---- a download that was damaged after it was made ready: the setup stops before it touches anything, and the PC goes on to Debian by itself
ready bad0
in_debian 'printf X | dd of=$m/lib/brackhorn-setup/system.sqfs.0 bs=1 seek=200000000 conv=notrunc status=none'
setup bad1 || true; has bad1 STEP-STOPPED; has bad1 "damaged or changed"; has bad1 DEBIAN-STARTED; has bad1 '"ok":false'; hasnt bad1 RUNS-FROM; hasnt bad1 DEBIAN-FAILED
in_debian 'split -b 300M -d -a1 $sys $m/lib/brackhorn-setup/system.sqfs.'
debian_starts un1 "$pc" "$v" unready; has un1 IS-UNREADY; has un1 "damaged or changed"
table "$pc" > "$w/table.after"; diff "$w/table.before" "$w/table.after" || fail "the partitions aren't what they were"

# ---- the power goes: while the system is read into memory, and at moments of the move. Debian starts each time, and it goes on from there
power_goes() { # NAME WORDS: the virtual PC is switched off the moment it says so
  MEM=$big start_it "$1" "$pc" both "$v" & local p=$! i
  for i in $(seq 1200); do grep -aqF -- "$2" "$w/$1" 2>/dev/null && break; kill -0 $p 2>/dev/null || break; sleep 0.25; done
  grep -aqF -- "$2" "$w/$1" || fail "$1 never said: $2"
  sudo pkill -9 -f "qemu-system-x86_64.*file=$pc" || true; wait $p || true
}
ready cut0; power_goes cutA "the system is in memory"
debian_starts cutA1 "$pc" "$v" asked; has cutA1 '"stopped":true'
ready cut1; power_goes cutB '"stage":"room"'
debian_starts cutB1 "$pc" "$v" asked; has cutB1 '"stopped":true'
ready cut2; power_goes cutC '"stage":"download"'
debian_starts cutC1 "$pc" "$v" asked; has cutC1 '"stopped":true'

# ---- and the whole way
ready ready3
setup move || fail "the move, from memory"; has move RUNS-FROM; has move MOVED; has move '"entry":true'; sfdisk --verify "$pc" | grep -q 'No errors' || fail "the partition table"
start_it new "$pc" both "$v" || fail "Brackhorn, started once"; has new NEW-IS-UP; has new '"beside":true'; has new "Dear Mom"
debian_starts after "$pc" "$v" asked; has after '"ok":true'; has after '"state":"beside"'      # nobody said "keep": Debian again
steps undo-here < <(echo "$V; hearth-move undo --only && hearth-move unready && echo UNDONE-HERE; umount /var")
debian_starts undo "$pc" "$v" undo-here; has undo UNDONE-HERE
table "$pc" > "$w/table.after"; diff "$w/table.before" "$w/table.after" || fail "the partitions aren't what they were at the end"; table_right "$pc" "at the end"
debian_starts end "$pc" "$v"
echo "without a USB stick: beside Hearth OS on Debian from memory, started once, Debian first after it and every file as it was; too little memory said first; a damaged download stopped before anything was touched; the power cut three times and gone on from there; all taken out again"
