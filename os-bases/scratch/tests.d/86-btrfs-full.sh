#!/usr/bin/env bash
# A Btrfs with not one block left, filled with large files, with tiny ones (its own records full), and with snapshots that hold everything:
# does it grow into the room that was kept back, at once, after a restart, and after the power went? Then a person can sign in, delete and write
# again, and it's whole. (BTRFS.md, "When the drive is full")   86-btrfs-full.sh OUT      SIZES="GB..." of the partitions; 2 GB of each is kept back
BIG=1
. "$(dirname "$0")/../install/vm.sh"
tiny_system; rm -f "$w"/full-*.txt
for gb in ${SIZES:-8 64 500}; do
  SYSTEM="$w/tiny.sqfs" DATA_MIB=512 "$here/disk.sh" "$out" "$w/full-pc.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4' >/dev/null
  steps full "$here/install/btrfs/full.py" < <(echo 'python3 /run/test/full.py /dev/vdc1 2048')
  # (a partition of Hearth's by its name: what opens drives leaves it alone)
  rm -f "$w/full.img"; truncate -s $((gb + 1))G "$w/full.img"; printf 'label: gpt\nstart=2048, size=%d, name="HEARTH-FULL"\n' $((gb * 2097152)) | sfdisk -q "$w/full.img"
  SECONDS_MOST="${MOST:-5400}" MEM=4096 "$here/run-disk.sh" "$w/full-pc.img" "$w/full-$gb" "$w/full.steps" -drive "file=$w/full.img,format=raw,if=virtio,discard=unmap,detect-zeroes=unmap" \
    || { grep -a 'FULL' "$w/full-$gb.txt" | tail -40; fail "$gb GB: it doesn't always grow when it's full"; }
  has "full-$gb" EVERY-WAY-GROWN; has "full-$gb" 'RIGHT pictures, power-cut'; grep -a 'FULL' "$w/full-$gb.txt" | cut -c1-260; rm -f "$w/full.img"
done
echo "a Btrfs with nothing left grew into the room kept back: $(cat "$w"/full-*.txt | grep -ac 'FULL RIGHT') times of $(cat "$w"/full-*.txt | grep -ac 'FULL ----')"
