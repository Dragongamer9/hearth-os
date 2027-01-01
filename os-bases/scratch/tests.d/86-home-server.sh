#!/usr/bin/env bash
# A home server on Hearth OS on Debian moved beside this Hearth (init/src/server.rs, ../apps/HOME-SERVER.md). The move says no to one unless a test asks,
# and this is that test: shared folders with the passwords people have, the people themselves with their numbers, its settings, backups, Tailscale's
# name for the PC and the drives' places come along as copies; a shared folder is opened with its password from before; Debian's are never
# written to; and undoing takes it all out again. The servers in containers aren't in it.   86-home-server.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
# ---- what Debian's helper would have made (hosts: hearth-home-server-helper), the password database by Samba itself
sv="$w/server"; sudo rm -rf "${sv:?}"; mkdir -p "$sv"/{add,etc/samba,etc/hearth/backup,var/lib/samba/private,var/lib/tailscale,var/lib/hearth}
getent passwd tv >/dev/null || { sudo groupadd -g 889 tv; sudo useradd -u 890 -g 889 --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin tv; }
[ "$(id -u tv):$(id -g tv)" = 890:889 ] || fail "the build machine has a tv of its own"
printf '[global]\n  passdb backend = tdbsam\n  private dir = %s\n  state directory = %s\n  cache directory = %s\n  lock directory = %s\n' "$sv/var/lib/samba/private" "$w/samba" "$w/samba" "$w/samba" > "$w/make.conf"; mkdir -p "$w/samba"
printf 'words of tv\nwords of tv\n' | sudo smbpasswd -c "$w/make.conf" -a -s tv || fail "a password database couldn't be made"
sudo test -s "$sv/var/lib/samba/private/passdb.tdb" || fail "there's no password database"
printf 'tv:x:890:889:Hearth home server person (sharing only):/nonexistent:/usr/sbin/nologin\n' > "$sv/add/passwd"
printf 'hearth-share:x:888:tv\ntv:x:889:\n' > "$sv/add/group"; printf 'tv:!:20100::::::\n' > "$sv/add/shadow"
printf '[global]\n   workgroup = WORKGROUP\n   passdb backend = tdbsam\n   include = /etc/samba/hearth-home-server.conf\n' > "$sv/etc/samba/smb.conf"
printf '[Films]\n   path = /var/home/sam/Films\n   valid users = sam tv\n   force user = sam\n   read only = yes\n[Media]\n   path = /var/mnt/Big/Media\n   valid users = sam\n   read only = yes\n' > "$sv/etc/samba/hearth-home-server.conf"; touch "$sv/etc/samba/.hearth-home-server-started"
echo '{}' > "$sv/etc/hearth/home-server.json"; echo 'a pretend one' > "$sv/etc/hearth/backup/password"; chmod 600 "$sv/etc/hearth/backup/password"
echo '{"pretend": true}' > "$sv/var/lib/tailscale/tailscaled.state"; chmod 700 "$sv/var/lib/tailscale"; echo '{}' > "$sv/var/lib/hearth/home-server-backups.json"
# two more drives of the PC's: one Hearth's home server gave a place by its number, one written down by its order
for n in big mine; do rm -f "$w/$n.img"; truncate -s 2G "$w/$n.img"; mkfs.btrfs -q -L "$n" "$w/$n.img"; done; id="$(sudo blkid -s UUID -o value "$w/big.img")"
printf 'UUID=%s /var/mnt/Big btrfs defaults,nofail,noatime,x-systemd.device-timeout=10s 0 0 # hearth-home-server\n/dev/sdb1 /mnt/Order btrfs defaults 0 0\n' "$id" > "$sv/etc/fstab"
l="$(sudo losetup -f --show "$w/big.img")"; mkdir -p "$w/at"; sudo mount "$l" "$w/at"; echo 'on the big drive' | sudo tee "$w/at/theirs" >/dev/null; sudo mkdir "$w/at/Media"; sudo umount "$w/at"; sudo losetup -d "$l"
drives() { echo "-drive file=$w/$1.img,format=raw,if=none,id=e1 -device virtio-blk-pci,drive=e1,serial=EXTRA$1,addr=0x1d -drive file=$w/$2.img,format=raw,if=none,id=e2 -device virtio-blk-pci,drive=e2,serial=EXTRA$2,addr=0x1e"; }
on_big() { local l; l="$(sudo losetup -r -f --show "$w/big.img")"; sudo mount -o ro "$l" "$w/at"; sudo bash -c "cd '$w/at' && find . ! -path . -printf '%p %y %U:%G %m %s\\n' | sort; sha256sum theirs"; sudo umount "$w/at"; sudo losetup -d "$l"; }
on_big > "$w/big.before"
sudo chmod 700 "$sv/var/lib/samba/private"; SERVER="$sv" "$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
table() { sfdisk -d "$1" | grep -v '^device' | sed "s#$1##"; }
move_steps; table "$pc" > "$w/table.before"
debian_starts deb0 "$pc" "$v"
# ---- without somebody's word it still says no
steps refused < <(echo "hearth-move look > /run/look; jq -r '.systems[0].stops[]' /run/look; jq -c '$PLAN' /run/look > /run/plan; hearth-move run < /run/plan || echo REFUSED")
from_stick refused "$pc" refused "$w/look.vars" || fail "looking"; has refused REFUSED; has refused "This PC is a home server"
# ---- with it
steps try < <(echo "hearth-move look > /run/look; jq -c '.systems[0].server' /run/look; jq -e '[.systems[0].server[].name] == [\"Shared folders\", \"Settings of the home server\", \"Backups\", \"Tailscale\", \"People who only share: tv\", \"The drive at /var/mnt/Big\", \"What the server apps keep, as a copy\"] and (.systems[0].serverStarts | startswith(\"Your home server starts here too, with the same settings\")) and (.systems[0].stays | any(.title | contains(\"/dev/sdb1 at /mnt/Order\")))' /run/look && echo NAMED
  jq -c '($PLAN) + {homeServer: \"anyway\"} | .kargs += [\"hearth.test.live=1\"]' /run/look > /run/plan; hearth-move run < /run/plan && echo MOVED")
steps new < <(cat <<'S'
# (what this Hearth finishes by itself, first of all: no internet here, so the program for backups waits, and the shared folders don't wait for it)
for _ in $(seq 60); do hearth-move finish --state > /run/fin; jq -e '.steps[] | select(.id == "server" and .state != "getting")' /run/fin >/dev/null && break; sleep 1; done; echo "the switches: $(cut -d. -f1 /proc/uptime) s after the start"
for _ in $(seq 400); do hearth-move finish --state > /run/fin; jq -e '[.steps[] | select(.state == "getting")] == []' /run/fin >/dev/null && break; sleep 1; done; cat /run/fin; tail -12 /run/log/server-finish.log
jq -e '(.steps[] | select(.id == "server")).state == "ready" and ([.steps[] | select(.state == "getting")] == []) and ([.steps[] | select(.state == "waits" and (.why | length) < 6)] == []) and (.steps[] | select(.id == "oss:vaultwarden")).state == "waits" and (.done | not)' /run/fin >/dev/null || { echo "NOT RIGHT: what finishes by itself"; exit 1; }
[ -e /data/system/server-finish.json ] && jq -c . /data/system/server-finish.json; for _ in $(seq 40); do pgrep -x smbd >/dev/null && break; sleep 0.5; done; pgrep -x smbd >/dev/null && echo SHARING-BY-ITSELF
is() { [ "$2" = "$3" ] || { echo "NOT RIGHT: $1 is '$2', not '$3'"; exit 1; }; }
is "tv" "$(grep '^tv:' /etc/passwd)" 'tv:x:890:889:Hearth home server person (sharing only):/nonexistent:/usr/sbin/nologin'
is "the group of people" "$(grep '^hearth-share:' /etc/group)" hearth-share:x:888:tv
is "the backups' password" "$(stat -c %a:%u /etc/hearth/backup/password) $(cat /etc/hearth/backup/password)" '600:0 a pretend one'
is "Tailscale's folder" "$(stat -c %a:%u /var/lib/tailscale) $(jq -r .pretend /var/lib/tailscale/tailscaled.state)" '700:0 true'
is "the backups' list" "$(cat /var/lib/hearth/home-server-backups.json)" '{}'
for _ in $(seq 60); do [ -e /var/mnt/Big/theirs ] && break; sleep 0.5; done; is "the big drive, in its place by its number" "$(cat /var/mnt/Big/theirs)" 'on the big drive'
grep -q ' /mnt/Order ' /proc/mounts && { echo "NOT RIGHT: a place given by a drive's order was used"; exit 1; }
# the servers' data: this Hearth's own copy, whoever it belongs to, and what's written in it isn't in Debian's
a="/home/sam/Server apps/Vaultwarden/data"; is "the vault" "$(cat "$a/db.sqlite3") $(stat -c %u:%g:%a "$a/db.sqlite3")" 'the vault 600032:600032:600'
grep -q 'Server.040apps ' /proc/mounts || { echo "NOT RIGHT: it isn't a copy: $(grep -i server /proc/mounts)"; exit 1; }
is "who may look in the copy's folder" "$(stat -c %u:%a "/home/sam/Server apps") $(stat -c %u:%a /home/sam/.local/share/hearth/nextcloud)" '1000:755 1000:700'
s=/home/sam/.local/state/nimbus/oss-server; [ -e $s/vaultwarden.ready ] || { echo "NOT RIGHT: the servers' states aren't here"; exit 1; }; echo '{"digest": "of the new one"}' > $s/vaultwarden.json
echo 'changed in the new one' > "$a/db.sqlite3"; echo new > "$a/more"; sync; is "the vault, changed here" "$(cat "$a/db.sqlite3")" 'changed in the new one'
is "the passwords' folder" "$(stat -c %a:%u /var/lib/samba/private)" 700:0
# (Samba's programs want an address to be there)
ip link set lo up; for d in /sys/class/net/*; do d="$(basename "$d")"; [ "$d" = lo ] || { ip link set "$d" up; ip addr add 192.0.2.5/24 dev "$d" 2>/dev/null; break; }; done; mkdir -p /run/samba /var/cache/samba /var/log/samba
testparm -s 2>/dev/null | grep -q '^\[Films\]' || { echo "NOT RIGHT: the shared folder isn't in Samba's settings"; exit 1; }
pdbedit -L 2>/dev/null | grep -q '^tv:890:' || { echo "NOT RIGHT: Samba doesn't know tv: $(pdbedit -L 2>&1 | tail -3)"; exit 1; }
for _ in $(seq 40); do smbclient -N -L 127.0.0.1 >/dev/null 2>&1 && break; sleep 0.5; done
is "the film, with tv's password from before" "$(cd /tmp && rm -f film && smbclient //127.0.0.1/Films -U 'tv%words of tv' -c 'get film' >/run/smb 2>&1; cat /tmp/film 2>/dev/null || tail -3 /run/smb)" 'a film'
smbclient //127.0.0.1/Films -U 'tv%other words' -c ls >/dev/null 2>&1 && { echo "NOT RIGHT: any password opens it"; exit 1; }
# the settings also say "Never" (which Debian never really shared) and that Films may be written to (there it couldn't): neither is so here
c=/etc/samba/hearth-home-server.conf; grep -q '^\[Films\]' $c && grep -q '^\[Media\]' $c && ! grep -q '^\[Never\]' $c && [ "$(grep -c 'read only = yes' $c)" = 2 ] && ! grep -q 'read only = no' $c || { echo "NOT RIGHT: more is shared than on Debian: $(grep -E '^\[|read only' $c | tr '\n' ' ')"; exit 1; }
smbclient //127.0.0.1/Films -U 'tv%words of tv' -c 'put /etc/hostname mine' >/dev/null 2>&1; [ ! -e /home/sam/Films/mine ] || { echo "NOT RIGHT: it can be written to"; exit 1; }
# and nothing listens for others but the shared folders (445 = 01BD)
o="$(cat /proc/net/tcp /proc/net/tcp6 | awk '$4 == "0A" {split($2, a, ":"); if (a[1] !~ /7F$/ && a[1] != "00000000000000000000000001000000") print a[2]}' | sort -u | tr '\n' ' ')"; is "what's open to the network" "$o" "01BD "
echo SERVER-THERE
S
)
from_stick move "$pc" try "$v" || fail "the move of a home server"; has move NAMED; has move MOVED
# (its drives in another order than before)
# shellcheck disable=SC2046
SECONDS_MOST=900 VARS="$v" "$here/run-disk.sh" "$pc" "$w/new" "$w/new.steps" $(drives mine big) || fail "this Hearth with the home server's things"; has new SHARING-BY-ITSELF; has new SERVER-THERE
debian_starts deb1 "$pc" "$v"
on_big > "$w/big.after"; diff "$w/big.before" "$w/big.after" || fail "something was written to the big drive"
from_stick undo "$pc" undo "$v" || fail "undoing"; has undo UNDONE
table "$pc" | diff "$w/table.before" - || fail "the partitions aren't what they were"; table_right "$pc" "after undoing"
debian_starts deb2 "$pc" "$v"
rm -f "${w:?}"/{pc,stick,big,mine}.img "${w:?}"/*.steps; sudo rm -rf "${sv:?}"
echo "a home server moved beside Debian, in a test only (the move still says no to one): a shared folder opened with the password from before, a wrong one refused; people, settings, backups' password, Tailscale's name and a drive's place (by its number, in another order) there with their rights, nothing written on that drive; what a server app keeps is a copy, changed here and not on Debian; Debian's files the same before and after; its sharing goes on by itself after the move, and what needs the internet waits and says so; undone. No server in a container was tried"
