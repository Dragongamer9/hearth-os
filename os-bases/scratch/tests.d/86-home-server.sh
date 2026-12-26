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
printf '[Films]\n   path = /var/home/sam/Films\n   valid users = tv\n   force user = sam\n   read only = no\n' > "$sv/etc/samba/hearth-home-server.conf"; touch "$sv/etc/samba/.hearth-home-server-started"
echo '{"version": 1}' > "$sv/etc/hearth/home-server.json"; echo 'a pretend one' > "$sv/etc/hearth/backup/password"; chmod 600 "$sv/etc/hearth/backup/password"
echo '{"pretend": true}' > "$sv/var/lib/tailscale/tailscaled.state"; chmod 700 "$sv/var/lib/tailscale"; echo '{}' > "$sv/var/lib/hearth/home-server-backups.json"
printf 'UUID=0f0e0f0e-11 /var/mnt/Big btrfs defaults,nofail,noatime 0 0 # hearth-home-server\n' > "$sv/etc/fstab"
sudo chmod 700 "$sv/var/lib/samba/private"; SERVER="$sv" "$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
table() { sfdisk -d "$1" | grep -v '^device' | sed "s#$1##"; }
move_steps; table "$pc" > "$w/table.before"
debian_starts deb0 "$pc" "$v"
# ---- without a test's word it still says no
steps refused < <(echo "hearth-move look > /run/look; jq -r '.systems[0].stops[]' /run/look; jq -c '$PLAN' /run/look > /run/plan; hearth-move run < /run/plan || echo REFUSED")
from_stick refused "$pc" refused "$w/look.vars" || fail "looking"; has refused REFUSED; has refused "This PC is a home server"
# ---- with it
steps try < <(echo "hearth-move look > /run/look; jq -c '.systems[0].server' /run/look; jq -e '[.systems[0].server[].name] == [\"Shared folders\", \"Settings of the home server\", \"Backups\", \"Tailscale\", \"People who only share: tv\", \"The drive at /var/mnt/Big\"]' /run/look && echo NAMED
  jq -c '($PLAN) + {homeServer: \"try\"}' /run/look > /run/plan; hearth-move run < /run/plan && echo MOVED")
steps new < <(cat <<'S'
is() { [ "$2" = "$3" ] || { echo "NOT RIGHT: $1 is '$2', not '$3'"; exit 1; }; }
is "tv" "$(grep '^tv:' /etc/passwd)" 'tv:x:890:889:Hearth home server person (sharing only):/nonexistent:/usr/sbin/nologin'
is "the group of people" "$(grep '^hearth-share:' /etc/group)" hearth-share:x:888:tv
is "the backups' password" "$(stat -c %a:%u /etc/hearth/backup/password) $(cat /etc/hearth/backup/password)" '600:0 a pretend one'
is "Tailscale's folder" "$(stat -c %a:%u /var/lib/tailscale) $(jq -r .pretend /var/lib/tailscale/tailscaled.state)" '700:0 true'
is "the backups' list" "$(cat /var/lib/hearth/home-server-backups.json)" '{}'
is "the drive's place" "$(grep -c '^UUID=0f0e0f0e-11 /var/mnt/Big .* # hearth-home-server$' /etc/fstab)" 1
is "the passwords' folder" "$(stat -c %a:%u /var/lib/samba/private)" 700:0
testparm -s 2>/dev/null | grep -q '^\[Films\]' || { echo "NOT RIGHT: the shared folder isn't in Samba's settings"; exit 1; }
pdbedit -L | grep -q '^tv:890:' || { echo "NOT RIGHT: Samba doesn't know tv: $(pdbedit -L 2>&1 | tail -3)"; exit 1; }
ip link set lo up; mkdir -p /run/samba /var/cache/samba /var/log/samba; pidof smbd >/dev/null || smbd -D; for _ in $(seq 40); do smbclient -N -L 127.0.0.1 >/dev/null 2>&1 && break; sleep 0.5; done
is "the film, with tv's password from before" "$(cd /tmp && rm -f film && smbclient //127.0.0.1/Films -U 'tv%words of tv' -c 'get film' >/run/smb 2>&1; cat /tmp/film 2>/dev/null || tail -3 /run/smb)" 'a film'
smbclient //127.0.0.1/Films -U 'tv%other words' -c ls >/dev/null 2>&1 && { echo "NOT RIGHT: any password opens it"; exit 1; }
echo SERVER-THERE
S
)
from_stick move "$pc" try "$v" || fail "the move of a home server"; has move NAMED; has move MOVED
start_it new "$pc" new "$v" || fail "this Hearth with the home server's things"; has new SERVER-THERE
debian_starts deb1 "$pc" "$v"
from_stick undo "$pc" undo "$v" || fail "undoing"; has undo UNDONE
table "$pc" | diff "$w/table.before" - || fail "the partitions aren't what they were"; table_right "$pc" "after undoing"
debian_starts deb2 "$pc" "$v"
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps; sudo rm -rf "${sv:?}"
echo "a home server moved beside Debian, in a test only (the move still says no to one): a shared folder opened with the password from before, a wrong one refused; people, settings, backups' password, Tailscale's name and a drive's place there with their rights; Debian's files the same before and after; undone. No server in a container was tried"
