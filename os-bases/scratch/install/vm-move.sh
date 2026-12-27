# For the tests of moving a PC from Hearth OS on Debian (tests.d/79-*, 82-*): sourced after vm.sh.
# The stick is vda, the steps vdb, and the drive Hearth OS on Debian is on vdc.
move_disk() { # IMG STEPS [WRITES]: qemu's words for them
  local d="-drive file=$1,format=raw,if=none,id=t"
  [ -z "${3:-}" ] || { : > "$3"; d="-blockdev driver=blklogwrites,node-name=t,file.driver=file,file.filename=$1,log.driver=file,log.filename=$3,log-sector-size=512"; }
  echo "-drive file=$2,format=raw,if=virtio,readonly=on $d -device virtio-blk-pci,drive=t,serial=DEBIANS,addr=0x1c${3:+,request-merging=off}"
}
command -v virt-fw-vars >/dev/null || sudo apt-get install -y -qq python3-virt-firmware >/dev/null
pick_stick() { [ ! -s "$1" ] || python3 "$here/install/test/pick-stick.py" "$1" "$2" || fail "the stick can't be picked"; }     # VARS STICK (a PC that never started has no list yet)
from_stick() { # NAME IMG STEPS VARS [WRITES]
  pick_stick "$4" "$w/stick.img"
  # shellcheck disable=SC2046
  SECONDS_MOST=1500 VARS="$4" "$here/run-disk.sh" "$w/stick.img" "$w/$1" "" $(move_disk "$2" "$w/$3.steps" "${5:-}")
}
start_it() { # NAME IMG STEPS VARS: what the PC starts by itself
  SECONDS_MOST=900 VARS="$4" "$here/run-disk.sh" "$2" "$w/$1" "$w/$3.steps"
}
debian_starts() { start_it "$1" "$2" "${4:-nothing}" "$3" || true; has "$1" DEBIAN-STARTED; hasnt "$1" DEBIAN-FAILED; [ -n "${USED:-}" ] || hasnt "$1" DESKTOP-SETTINGS-WRITTEN; }
PLAN='.systems[0] | {disk, id, uuid, kargs: ["console=ttyS0", "hearth.test=1", "hearth.test.run=/dev/vdb"]}'
move_steps() {
  steps nothing < <(echo true)
  steps run < <(echo "hearth-move look > /run/look; jq -c . /run/look; jq -c '$PLAN' /run/look > /run/plan; hearth-move run < /run/plan && echo MOVED")
  steps undo < <(echo "hearth-move look | jq -c '$PLAN' > /run/plan; hearth-move undo < /run/plan && echo UNDONE")
}
# The drive's list of partitions: both copies of it whole and the same, as another program (sgdisk) and the bytes say.
table_right() { # IMG WHEN
  local s; s="$(sgdisk -v "$1" 2>&1)" || fail "the partition table, $2: $(tr '\n' ' ' <<<"$s")"
  grep -q '^No problems found' <<<"$s" && ! grep -qiE 'problem:|mismatch|corrupt|differ|damaged' <<<"$s" || fail "the partition table, $2: $(tr '\n' ' ' <<<"$s")"
  cmp <(dd if="$1" bs=512 skip=2 count=32 status=none) <(tail -c $((33 * 512)) "$1" | head -c $((32 * 512))) || fail "the partition table's two copies differ, $2"
}
