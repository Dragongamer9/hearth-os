#!/usr/bin/env bash
# People's folders on another partition, the way a PC that comes from Hearth OS on Debian has them (init/src/home.rs, ../MOVE-FROM-DEBIAN.md):
# used where they are, with nothing made or changed in them by a start; and with that partition gone, damaged, full, asleep, or the note of it
# damaged: said, nobody can sign in to an empty folder, nothing is written.   78-home-elsewhere.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
SYSTEM="$w/system.sqfs" DATA_MIB=1024 "$here/disk.sh" "$out" "$w/he.img" 'good=a' empty 'hearth.test.run=/dev/vdb loglevel=4'
# ---- the other Hearth's btrfs: its system in `root`, everybody's folders in `home`
b="$w/deb.img"; m="$w/deb.at"; rm -f "$b"; truncate -s 3G "$b"; mkfs.btrfs -q -L hearth "$b"; mkdir -p "$m"
closed() { mountpoint -q "$m" && sudo umount "$m"; true; }; trap closed EXIT
sudo mount -o loop "$b" "$m"; for s in root home; do sudo btrfs -q subvolume create "$m/$s"; done
sudo mkdir -p "$m/root/ostree/deploy/default/var/swap" "$m/root/ostree/repo"
sudo bash -c "h='$m/home/hearth'; mkdir -p \$h/{Documents,.config/nimbus,.local/share/hearth/parts/mantel/9}; echo 'Dear Mom' > \$h/Documents/letter; echo '{\"look\": \"glass\"}' > \$h/.config/nimbus/a.json
  echo debians > \$h/.local/share/hearth/parts/mantel/part.json; chown -R 1000:1000 \$h; chmod 700 \$h"
sudo umount "$m"; uuid="$(sudo blkid -s UUID -o value "$b")"
theirs() { sudo mount -o loop,ro "$1" "$m"; sudo bash -c "cd '$m' && find . -printf '%p %y %U:%G %m %s %T@ %l\n' | LC_ALL=C sort; find . -type f -exec sha256sum {} +  | LC_ALL=C sort"; sudo umount "$m"; }
theirs "$b" > "$w/theirs.before"
# ---- used where they are
cp "$here/install/test/signin.py" "$w/signin.py"
echo "{\"fs\": \"btrfs\", \"uuid\": \"$uuid\", \"folder\": \"home\"}" > "$w/home.json"
steps he "$w/home.json" "$w/signin.py" < <(cat <<'S'
n="$(cat /data/system/step 2>/dev/null || echo 0)"; next() { echo $((n + 1)) > /data/system/step; sync; exit 10; }
who() { printf 'hearth:words\n' | chpasswd 2>/dev/null; python3 /run/test/signin.py hearth words; }
wrong() { echo "NOT RIGHT at step $n: $*"; exit 1; }
case "$n" in
  0) who | tee /run/said; grep -q '^LET-IN' /run/said || wrong "signing in, before anything is changed"; cp /run/test/home.json /data/system/home.json; next ;;
  1) cat /run/log/hearth-init.log | grep "people's folders"; [ "$(cat /home/hearth/Documents/letter)" = 'Dear Mom' ] && [ "$(cat /var/home/hearth/Documents/letter)" = 'Dear Mom' ] && [ "$(cat /Users/hearth/Documents/letter)" = 'Dear Mom' ] || wrong "the files"
     [ -e /home/hearth/AppData ] || [ -e /home/hearth/.hidden ] || [ -e /home/hearth/Music ] && wrong "a start made things in their folder"
     [ -e /home/hearth/.local/share/hearth/parts/mantel ] && wrong "the other system's copies of Hearth's apps are used"
     mkdir -p /home/hearth/.local/share/hearth/parts/mantel; echo ours > /home/hearth/.local/share/hearth/parts/mantel/part.json
     who | tee /run/said; grep -q '^LET-IN' /run/said || wrong "signing in"; sleep 6; grep -q "$(cut -d'"' -f8 /run/test/home.json)" /run/hearth/drives.json 2>/dev/null && wrong "their partition got a drive letter"
     echo USED-WHERE-THEY-ARE; next ;;
  2) [ "$(cat /home/hearth/.local/share/hearth/parts/mantel/part.json)" = ours ] || wrong "this system's own copies aren't kept"; echo NOTHING-ELSE-MADE ;;
esac
S
)
go() { SECONDS_MOST=600 "$here/run-disk.sh" "$w/he.img" "$w/$1" "$w/$2.steps" -drive "file=$3,format=raw,if=virtio"; }
go he he "$b" || fail "people's folders on another partition"
has he USED-WHERE-THEY-ARE; has he NOTHING-ELSE-MADE
theirs "$b" > "$w/theirs.after"
# What a start may write there: the (empty) folders its own parts' copies and its browser's profile are laid over (Debian's browser starts a
# new profile in an empty one: os/system_files/usr/bin/hearth-browser), and the drives' letters, which both systems keep in the same file.
cut_times() { sed -E 's/ [0-9.]+ $/ /; s/ [0-9.]+( [^ ]*)$/\1/' "$1"; }
diff <(cut_times "$w/theirs.before") <(cut_times "$w/theirs.after") > "$w/theirs.diff" || true
if grep '^[<>]' "$w/theirs.diff" | grep -vE '\./home/hearth/(\.local(/state(/hearth(/parts)?)?)?|\.config/hearth) d |\./home/hearth/\.local/share/nimbus(/hearth-browser d 1000:1000 700| d 1000:1000 755) |\./home/hearth/\.config/hearth/drive-letters\.json( f 1000:1000 |$)' > "$w/theirs.more"; then
  fail "a start changed something in their folders: $(head -12 "$w/theirs.more" | tr '\n' '|')"; fi
# ... which Debian's own code reads: the letters in it stay, and it adds to them
sudo mount -o loop,ro "$b" "$m"; mkdir -p "$w/letters/hearth"; sudo cat "$m/home/hearth/.config/hearth/drive-letters.json" > "$w/letters/hearth/drive-letters.json"; sudo umount "$m"
PYTHONDONTWRITEBYTECODE=1 python3 - "$here/../../hosts/linux/desktop/shell" "$w/letters/hearth/drive-letters.json" <<'P' || fail "Debian can't read the drives' letters"
import json, sys
sys.path.insert(0, sys.argv[1])
import hearth_drive_letters as d
was = d.load(sys.argv[2]); print('letters written here:', was); assert was and all(len(v['letter']) == 1 for v in was.values())
new = d._write(lambda x: x.__setitem__('uuid:new', {'letter': 'Y', 'name': 'n', 'path': '/p', 'kind': 'drive'}), sys.argv[2])
assert {k: v['letter'] for k, v in was.items()}.items() <= {k: v['letter'] for k, v in d.load(sys.argv[2]).items()}.items() and 'uuid:new' in new
P
echo "their folders after three starts: only the drives' letters (which Debian reads) and two empty folders are new (.local/state/hearth/parts, and the browser's, only theirs to look in)"
# ---- Previous versions there too, made by Debian's own helper in Debian's own place, so either system finds the other's
cp --sparse=always "$b" "$w/pv.img"; truncate -s 16G "$w/pv.img"; sudo mount -o loop "$w/pv.img" "$m"; sudo btrfs -q filesystem resize max "$m"
sudo mkdir -p "$m/home/.hearth-snapshots"; sudo btrfs -q subvolume snapshot -r "$m/home" "$m/home/.hearth-snapshots/2026-12-01_1200"; sudo umount "$m"
steps pv "$here/../../hosts/linux/desktop/shell/hearth_settings_io.py" < <(cat <<'S'
mkdir -p /run/share/desktop/shell; cp /run/test/hearth_settings_io.py /run/share/desktop/shell/; export NIMBUS_SHARE=/run/share    # (the small system is without the desktop)
wrong() { echo "NOT RIGHT: $*"; exit 1; }; H=/usr/libexec/nimbus
as() { su hearth -c "$1"; }
$H/hearth-storage-helper restore-points > /run/o; cat /run/o; jq -e '.available and .points[0].name == "2026-12-01_1200"' /run/o || wrong "the one Debian made isn't seen"
[ "$(as 'cat /home/.hearth-snapshots/2026-12-01_1200/hearth/Documents/letter')" = "Dear Mom" ] || wrong "Debian's can't be read"
$H/hearth-hwset set disk.snapshots daily && systemctl is-active hearth-snapshots.timer || wrong "they can't be turned on"
$H/hearth-hwset snapshot > /run/o; cat /run/o; a="$(jq -r .made /run/o)"; [ -n "$a" ] && [ "$a" != null ] || wrong "none was made"
as 'echo changed > /home/hearth/Documents/letter'; as "cp -p /home/.hearth-snapshots/$a/hearth/Documents/letter /home/hearth/Documents/letter"; [ "$(cat /home/hearth/Documents/letter)" = "Dear Mom" ] || wrong "it can't be brought back"
$H/hearth-storage-helper restore-points | jq -e '(.points | length) == 2' || wrong "both aren't there"; $H/hearth-hwset scrub | jq -e .ok || wrong "checking it"; sync; echo VERSIONS-OF-BOTH
S
)
go pv pv "$w/pv.img" || fail "Previous versions on a PC that moved"; has pv VERSIONS-OF-BOTH; echo "RIGHT Previous versions on a PC that moved from Debian"; rm -f "$w/pv.img"
# ---- and when it can't be used
steps no "$w/signin.py" < <(cat <<'S'
wrong() { echo "NOT RIGHT: $*"; exit 1; }
cat /run/hearth/home-missing || wrong "it isn't said"
python3 /run/test/signin.py hearth words | tee /run/said; grep -q '^NOT-LET-IN' /run/said && grep -q "TOLD: Your files can't be opened" /run/said || wrong "somebody could sign in, or isn't told why"
( : > /home/x ) 2>/dev/null && wrong "something can be written where their files should be"
[ -z "$(ls -A /home)" ] || wrong "/home isn't empty: $(ls -A /home)"
echo SAID-AND-KEPT-OUT
S
)
no() { # NAME WORDS [HOME DISK]: a start without them
  local s="${3:-}" was=""; [ -z "$s" ] || was="$(sha256sum < "$s")"
  if [ -n "$s" ]; then go "$1" no "$s" || fail "$1"; else SECONDS_MOST=600 "$here/run-disk.sh" "$w/he.img" "$w/$1" "$w/no.steps" || fail "$1"; fi
  has "$1" SAID-AND-KEPT-OUT; has "$1" "$2"; [ -z "$s" ] || [ "$(sha256sum < "$s")" = "$was" ] || fail "$1: their partition was written to"
  echo "$1: said, nobody let in, nothing written"
}
no gone "the part of the drive they're on isn't there"
cp --sparse=always "$b" "$w/hurt.img"; dd if=/dev/zero of="$w/hurt.img" bs=1M seek=20 count=44 conv=notrunc status=none; dd if=/dev/zero of="$w/hurt.img" bs=4K seek=16385 count=300000 conv=notrunc status=none
no damaged "Your files can't be opened" "$w/hurt.img"
cp --sparse=always "$b" "$w/hurt.img"; sudo mount -o loop "$w/hurt.img" "$m"; sudo bash -c "head -c 1000000 /dev/zero > '$m/root/ostree/deploy/default/var/swap/hearth-hibernate'; printf 'S1SUSPEND\0' | dd of='$m/root/ostree/deploy/default/var/swap/hearth-hibernate' bs=1 seek=4086 conv=notrunc status=none"; sudo umount "$m"
no asleep "the other Hearth is asleep" "$w/hurt.img"
cp --sparse=always "$b" "$w/hurt.img"; sudo mount -o loop "$w/hurt.img" "$m"; sudo mv "$m/home" "$m/elsewhere"; sudo umount "$m"
no moved "the folder they were in isn't there" "$w/hurt.img"
# full: that's no reason to keep anybody out
cp --sparse=always "$b" "$w/hurt.img"; sudo mount -o loop "$w/hurt.img" "$m"; sudo dd if=/dev/zero of="$m/home/hearth/big" bs=1M status=none 2>/dev/null || true; sudo sync; sudo umount "$m"
steps full "$w/signin.py" < <(echo 'cat /home/hearth/Documents/letter; python3 /run/test/signin.py hearth words | grep -q "^LET-IN" && echo FULL-BUT-LET-IN')
go full full "$w/hurt.img" || fail "a full one"; has full FULL-BUT-LET-IN; has full DISK-NEARLY-FULL
# the note of where they are, damaged
steps spoil < <(echo 'echo "{" > /data/system/home.json; sync'); go spoil spoil "$b" || fail "spoiling the note"
no note "note of where they are is damaged" "$b"
rm -f "${w:?}"/{he,deb,hurt}.img "${w:?}"/*.steps
echo "people's folders used on the other Hearth's own partition, with only the drives' letters (Debian reads them) and empty folders written there; with it gone, damaged, asleep, moved, or the note damaged: said at the sign-in, nobody let in, nothing written; full: still let in"
