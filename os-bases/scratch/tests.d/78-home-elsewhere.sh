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
theirs() { sudo mount -o loop,ro "$1" "$m"; sudo bash -c "cd '$m' && find . -printf '%p %y %U:%G %m %s %T@ %l\n' | sort; find . -type f -exec sha256sum {} +  | sort"; sudo umount "$m"; }
theirs "$b" > "$w/theirs.before"
# ---- used where they are
cat > "$w/signin.py" <<'P'
"""Signs in the way the login screen does (PAM's "greetd"), with a password: what it's told, and whether it's let in."""
import ctypes, sys
from ctypes import POINTER, CFUNCTYPE, Structure, c_char_p, c_int, c_void_p, cast
pam, libc = ctypes.CDLL('libpam.so.0'), ctypes.CDLL(None)
libc.calloc.restype = libc.strdup.restype = c_void_p
class Msg(Structure): _fields_ = [('style', c_int), ('msg', c_char_p)]
class Resp(Structure): _fields_ = [('resp', c_void_p), ('code', c_int)]
CONV = CFUNCTYPE(c_int, c_int, POINTER(POINTER(Msg)), POINTER(POINTER(Resp)), c_void_p)
class Conv(Structure): _fields_ = [('conv', CONV), ('data', c_void_p)]
@CONV
def conv(n, msgs, resp, _):
    r = cast(libc.calloc(n, ctypes.sizeof(Resp)), POINTER(Resp))
    for i in range(n):
        m = msgs[i].contents
        if m.style in (1, 2): r[i].resp = libc.strdup(sys.argv[2].encode())
        else: print('TOLD:', m.msg.decode())
    resp[0] = r
    return 0
h = c_void_p(); c = Conv(conv, None)
pam.pam_start(b'greetd', sys.argv[1].encode(), ctypes.byref(c), ctypes.byref(h))
r = pam.pam_authenticate(h, 0) or pam.pam_acct_mgmt(h, 0)
print('LET-IN' if r == 0 else 'NOT-LET-IN')
P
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
# (only the folders the bind mounts sit on were made: .local/state/hearth/parts, and the times of the folders they're in)
diff <(sed -E 's/ [0-9.]+ $/ /; s/ [0-9.]+( [^ ]*)$/\1/' "$w/theirs.before") <(sed -E 's/ [0-9.]+ $/ /; s/ [0-9.]+( [^ ]*)$/\1/' "$w/theirs.after") > "$w/theirs.diff" || true
grep '^[<>]' "$w/theirs.diff" | grep -vE '\./home/hearth/\.local(/state(/hearth(/parts)?)?)? d ' && { cat "$w/theirs.diff"; fail "a start changed something in their folders"; }
echo "their folders after three starts: only the empty .local/state/hearth/parts is new"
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
echo "people's folders used on the other Hearth's own partition, with nothing changed in them; with it gone, damaged, asleep, moved, or the note damaged: said at the sign-in, nobody let in, nothing written; full: still let in"
