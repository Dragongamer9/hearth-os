#!/usr/bin/env bash
# A PC with Hearth OS on Debian gets this Hearth beside it, and goes back (init/src/moving.rs, ../MOVE-FROM-DEBIAN.md): the look changes
# nothing; after every step Debian starts and every file is what it was; it goes on starting first until "keep"; there and back three
# times; and what's in the way is said before anything changes.   79-move-from-debian.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
move_steps
table() { sfdisk -d "$1" | grep -v '^device' | sed "s#$1##"; }
table "$pc" > "$w/table.before"
debian_starts deb0 "$pc" "$v"

# ---- a look: what's there, what comes along; not one byte written
steps look < <(echo 'hearth-move look > /run/look; cat /run/look; jq -e ".systems | length == 1 and (.[0] | .state == \"new\" and .stops == [] and .people[0].name == \"sam\" and .people[0].admin and .comes.name == \"sams-tower\" and .comes.timezone == \"Europe/Berlin\" and .comes.networks == 1 and .comes.bluetooth == 1 and .comes.printers == 1 and .comes.flathub and .take > 0)" /run/look && d="$(ls /usr/lib/hearth-decky/PluginLoader 2>/dev/null | wc -l)" && jq -e --argjson d "$d" ".systems[0] | .comes.storeApps == 1 and .comes.deckyPlugins == \$d and ([.stays[] | select(.title | startswith(\"Decky\"))] | length) == 1 - \$d and ([.stays[] | select(.title | contains(\"the Store\")) | [.kind, .title, .text]] == [[\"mid\", \"1 app from the Store\", \"Get it again: Pretend App. Its settings are there.\"]])" /run/look && echo LOOKED; hearth-move look --read-all > /run/all; jq -c ".systems[0] | {readAll, stops}" /run/all; jq -e ".systems[0].readAll" /run/all && echo READ-ALL')
was="$(stat -c '%y %b' "$pc")"; from_stick look "$pc" look "$w/look.vars" || fail "looking"
has look LOOKED; has look READ-ALL; [ "$(stat -c '%y %b' "$pc")" = "$was" ] || fail "looking wrote to the drive"

# ---- the new Hearth, with everything that comes along; `new` runs in it
cp "$here/install/test/signin.py" "$w/signin.py"
steps new "$w/signin.py" < <(cat <<'S'
is() { [ "$2" = "$3" ] || { echo "NOT RIGHT: $1 is '$2', not '$3'"; exit 1; }; }
s="$(hearth-move status)"; echo "$s"; is "beside" "$(echo "$s" | jq -c .)" '{"beside":true,"first":false,"heldApps":["org.example.App"],"homes":true}'
is "the PC's name" "$(cat /proc/sys/kernel/hostname)" sams-tower
is "the time zone" "$(readlink /etc/localtime)" ../usr/share/zoneinfo/Europe/Berlin
is "the keyboard" "$(grep -c 'XKBLAYOUT="de"' /etc/default/keyboard)" 1
is "how signing in goes" "$(jq -r .mode+.user /etc/hearth/signin.json)" startsam
is "whose home" "$(stat -c %U:%a /home/sam)" sam:700
is "the letter" "$(cat /home/sam/Documents/letter)" "Dear Mom"
is "the letter, through a link Debian made" "$(cat /home/sam/Papers/letter)" "Dear Mom"
is "the game's folder, where Steam wrote it down" "$([ -s "$(jq -Rrs 'capture("path\"\\s+\"(?<p>[^\"]+)").p' "/home/sam/.steam/steam/steamapps/libraryfolders.vdf")/steamapps/common/Pretend Game/data" ] && echo there)" there
is "Debian's Steam is the one used" "$(HOME=/home/sam hearth-steam status | jq -c .installed) $(HOME=/home/sam $(sed -n 's/^Exec=\([^ ]*\).*/\1/p' /home/sam/.local/share/applications/steam.desktop) one)" "true pretend Steam one"
is "Mantel's settings" "$(jq -r .look /home/sam/.local/share/nimbus/desktop.json)" glass
is "an app from Flathub" "$(cmp /var/lib/flatpak/repo/objects/ab/cd.file /var/lib/flatpak/app/org.example.App/current/files/app && stat -c %h /var/lib/flatpak/repo/objects/ab/cd.file)" 2
is "the apps that came along keep their version" "$(flatpak mask --system | grep -c org.example.App)" 1
is "the network" "$(stat -c %a:%U /etc/NetworkManager/system-connections/Home.nmconnection)" 600:root
is "the headphones' key" "$(grep -c 00112233445566778899AABBCCDDEEFF '/var/lib/bluetooth/AA:BB:CC:DD:EE:FF/11:22:33:44:55:66/info')" 1
is "the printer" "$(grep -c '^<DefaultPrinter Office>' /etc/cups/printers.conf)" 1
is "the other system's copies of Hearth's apps" "$(ls -A /home/sam/.local/share/hearth/parts)" ""
is "containers' numbers" "$(cat /etc/subuid)" sam:600000:65536
grep -q '^nobody-here:' /etc/passwd && { echo "NOT RIGHT: somebody from an older version"; exit 1; }
python3 /run/test/signin.py sam 'correct horse' | grep -q '^LET-IN' || { echo "NOT RIGHT: the password"; exit 1; }
python3 /run/test/signin.py sam 'wrong horse' | grep -q '^NOT-LET-IN' || { echo "NOT RIGHT: any password works"; exit 1; }
echo "made here $(date +%s)" >> /home/sam/Documents/from-the-new-one; chown 1000:1000 /home/sam/Documents/from-the-new-one; sync
[ ! -f /run/test/then ] || { sh /run/test/then || exit 1; }
echo NEW-HAS-EVERYTHING
S
)
echo 'hearth-move keep && hearth-move status | jq -e ".first and .heldApps == []" && ! flatpak mask --system | grep org.example.App && echo KEPT' > "$w/new.d/then"; cp -r "$w/new.d" "$w/keep.d"; pack keep
echo 'hearth-move status | jq -e ".first | not"' > "$w/new.d/then"; pack new
steps back < <(echo 'hearth-move status | jq -e .first && hearth-move back > /run/b && cat /run/b && sed "s/^result: //" /run/b | jq -e ".changed > 0 and (.staysHere | length) == 3" && hearth-move changed | jq -e "[.changed[] | select(endswith(\"sam/Documents/from-the-new-one\"))] | length == 1" && echo changed > /home/sam/Documents/letter && hearth-move restore sam/Documents/letter && [ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /home/sam/Documents/letter.from-the-new-hearth)" = changed ] && rm /home/sam/Documents/letter.from-the-new-hearth && hearth-move status | jq -e ".first | not" && echo BACK')
steps from-debian < <(echo '[ -s /h/sam/Documents/from-the-new-one ] || exit 1; hearth-move look; hearth-move undo --only && echo UNDONE-FROM-DEBIAN')

for n in 1 2 3; do
  from_stick "move$n" "$pc" run "$v" || fail "the move ($n)"
  has "move$n" MOVED; has "move$n" '"entry":true'; sfdisk --verify "$pc" | grep -q 'No errors' || fail "the partition table ($n)"
  start_it "new$n" "$pc" new "$v" || fail "the new Hearth, started once ($n)"; has "new$n" NEW-HAS-EVERYTHING
  debian_starts "deb$n" "$pc" "$v"                                   # nobody said "keep": Debian again
  from_stick "again$n" "$pc" run "$v" || fail "trying it once more ($n)"; has "again$n" '"again":true'
  start_it "keep$n" "$pc" keep "$v" || true; has "keep$n" KEPT
  start_it "back$n" "$pc" back "$v" || fail "it doesn't start first after 'keep' ($n)"; has "back$n" BACK
  if [ $n = 2 ]; then
    debian_starts "deb-back$n" "$pc" "$v"; from_stick "undo$n" "$pc" undo "$v" || fail "undoing from the stick"; has "undo$n" UNDONE
  else debian_starts "deb-back$n" "$pc" "$v" from-debian; has "deb-back$n" UNDONE-FROM-DEBIAN; fi
  table "$pc" > "$w/table.after"; diff "$w/table.before" "$w/table.after" || fail "the partitions aren't what they were ($n)"
  table_right "$pc" "after undoing ($n)"
  debian_starts "deb-end$n" "$pc" "$v"
done
l="$(sudo losetup -fP --show "$pc")"; sudo btrfs check --readonly "${l}p3" > "$w/check.txt" 2>&1 || { sudo losetup -d "$l"; tail -20 "$w/check.txt"; fail "Debian's file system"; }
mkdir -p "$w/at"; sudo mount -o ro,subvolid=5 "${l}p3" "$w/at"; sudo ls -A "$w/at" | tr '\n' ' ' > "$w/left"; sudo umount "$w/at"; sudo losetup -d "$l"
[ "$(cat "$w/left")" = 'home root ' ] || fail "something was left on the drive: $(cat "$w/left")"

# ---- what's in the way is said, and nothing is changed
steps refused < <(echo "hearth-move look > /run/look; jq -r '.systems[0].stops[]' /run/look; jq -c '$PLAN' /run/look > /run/plan; hearth-move run < /run/plan || echo REFUSED")
stops() { # NAME WORDS COMMANDS...: with Debian's btrfs changed so (its top at \$m)
  local l; l="$(sudo losetup -fP --show "$pc")"; sudo mount -o subvolid=5 "${l}p3" "$w/at"; sudo m="$w/at" bash -c "$3"; sudo umount "$w/at"; sudo losetup -d "$l"
  local was; was="$(stat -c '%y %b' "$pc")"; from_stick "$1" "$pc" refused "$w/look.vars" || fail "$1"
  has "$1" REFUSED; has "$1" "$2"; [ "$(stat -c '%y %b' "$pc")" = "$was" ] || fail "$1: something was written"
}
var=root/ostree/deploy/default/var
stops server "This PC is a home server" "mkdir -p \$m/home/sam/.config/containers/systemd; touch \$m/home/sam/.config/containers/systemd/immich.container"
stops asleep "is asleep" "rm -r \$m/home/sam/.config/containers; head -c 4096 /dev/zero > \$m/$var/swap/hearth-hibernate; printf 'S1SUSPEND\0' | dd of=\$m/$var/swap/hearth-hibernate bs=1 seek=4086 conv=notrunc status=none"
stops full "There isn't enough room" "rm \$m/$var/swap/hearth-hibernate; fallocate -l 45G \$m/home/sam/big"

# ---- a block that's damaged (and AI models, which alone don't make a PC a home server): all of the drive is read before anything is changed, and that stops it. With it gone again the count stays, and it goes on
# (the owner's laptop, Dec 31, 2026: 173 counted once, none left, and the stick said only "a new drive comes first")
l="$(sudo losetup -fP --show "$pc")"; sudo mount -o subvolid=5 "${l}p3" "$w/at"; sudo rm -f "$w/at/home/sam/big"
head -c 1048576 /dev/urandom | sudo tee "$w/at/home/sam/broken" >/dev/null; sudo sync
at="$(sudo filefrag -v -b4096 "$w/at/home/sam/broken" | awk '$1 == "0:" {sub(/\.\..*/, "", $4); print $4; exit}')"; sudo umount "$w/at"
on="$(sudo btrfs-map-logical -l $((at * 4096)) "${l}p3" | sed -n 's/.*physical \([0-9]*\).*/\1/p' | head -1)"; [ -n "$on" ] || fail "where the file is on the drive"
sudo dd if=/dev/zero of="${l}p3" bs=4096 count=1 seek="$on" oflag=seek_bytes conv=notrunc,fsync status=none
sudo mount -o subvolid=5 "${l}p3" "$w/at"; sudo cat "$w/at/home/sam/broken" >/dev/null 2>&1 && fail "the block isn't damaged"; sudo umount "$w/at"; sudo losetup -d "$l"
from_stick damaged "$pc" refused "$v" || fail damaged; has damaged REFUSED; has damaged "reading all of it first"; has damaged "on the drive is damaged"
l="$(sudo losetup -fP --show "$pc")"; sudo mount -o subvolid=5 "${l}p3" "$w/at"; sudo rm "$w/at/home/sam/broken"; sudo mkdir -p "$w/at/$var/lib/hearth/apps/ollama/bin"; echo x | sudo tee "$w/at/$var/lib/hearth/apps/ollama/bin/ollama" >/dev/null; sudo btrfs -q subvolume create "$w/at/$var/lib/portables"; sudo btrfs -q subvolume create "$w/at/$var/lib/portables/inner"; sudo umount "$w/at"
sudo mount -o ro "${l}p3" "$w/at"; sudo btrfs device stats "$w/at" | grep -Eq 'corruption_errs +[1-9]' || fail "the count went away by itself"; sudo umount "$w/at"; sudo losetup -d "$l"
from_stick once "$pc" run "$v" || fail "damaged once, and gone"; has once "reading all of it first"; has once MOVED; has once "Your AI models"

# ---- "we need to clear it off the laptop" (the owner, Dec 31, 2026): Hearth OS goes for good, people's folders stay; only once Brackhorn was kept and is first
steps clear < <(cat <<'S'
hearth-move clear --for-good && { echo "NOT RIGHT: taken off before it was kept"; exit 1; }
hearth-move keep || exit 1
hearth-move clear | grep '"can":true' || exit 1
(cd /home/sam && find . -type f -exec sha256sum {} + | sort -k2) > /data/system/was; [ "$(wc -l < /data/system/was)" -gt 400 ] || exit 1
(cd /home/sam && jq -cS '.drives | map_values(.letter)' .config/hearth/drive-letters.json > /data/system/letters) || exit 1
hearth-move clear --for-good || exit 1
hearth-move status | jq -e '.beside == false and .cleared and .first' || exit 1
hearth-move back && { echo "NOT RIGHT: back to nothing"; exit 1; }
hearth-move clear --for-good || { echo "NOT RIGHT: it can't be said again"; exit 1; }
echo CLEARED-IT
S
)
steps cleared < <(cat <<'S'
sleep 6; l="$(hearth-move list)"; echo "LIST $l"
case "$l" in *"(Debian)"*) echo "NOT RIGHT: its line is still there"; exit 1;; esac
hearth-move status; [ "$(hearth-move status | jq .cleared)" = true ] || { echo "NOT RIGHT: it isn't said to be gone"; exit 1; }
cd /home/sam; sha256sum --quiet -c /data/system/was > /run/wrong 2>&1 || true
grep -v -E "nimbus/desktop.json|hearth-app@|hearth/drive-letters.json|WARNING" /run/wrong > /run/wrong2 || true; head -5 /run/wrong2
[ ! -s /run/wrong2 ] || { echo "NOT RIGHT: people's files"; exit 1; }
# (where each drive is opened is written down again once the old system's is gone: every drive has to keep its letter)
jq -cS --argjson was "$(cat /data/system/letters)" '[.drives | map_values(.letter) | to_entries[] | select(.key as $k | $was[$k] != null)] | from_entries == $was' .config/hearth/drive-letters.json | grep -qx true || { echo "NOT RIGHT: the drives' letters: $(cat /data/system/letters) and now $(jq -c .drives .config/hearth/drive-letters.json)"; exit 1; }
cmp /var/lib/flatpak/repo/objects/ab/cd.file /var/lib/flatpak/app/org.example.App/current/files/app || { echo "NOT RIGHT: the apps from Flathub"; exit 1; }
echo STILL-ALL-THERE
S
)
start_it clear "$pc" clear "$v" || fail "taking Hearth OS off"; has clear CLEARED-IT
start_it cleared1 "$pc" cleared "$v" || fail "after that"; has cleared1 STILL-ALL-THERE
rm -f "${v:?}"; start_it cleared2 "$pc" cleared "$v" || fail "with the PC's list forgotten"; has cleared2 STILL-ALL-THERE
steps gone < <(echo "hearth-move look | jq -e '.systems == []' && ! hearth-move undo --only && echo NOTHING-TO-UNDO")
from_stick gone "$pc" gone "$v" || fail "from the stick after that"; has gone NOTHING-TO-UNDO; table_right "$pc" "after Hearth OS was taken off"
l="$(sudo losetup -fP --show "$pc")"; sudo btrfs check --readonly "${l}p3" > "$w/check.txt" 2>&1 || { sudo losetup -d "$l"; tail -20 "$w/check.txt"; fail "the file system people's folders are on"; }
sudo mount -o ro,subvolid=5 "${l}p3" "$w/at"; sudo ls -A "$w/at" | tr '\n' ' ' > "$w/left"; sudo umount "$w/at"; sudo losetup -d "$l"
[ "$(cat "$w/left")" = '.hearth-move hearth-flatpak home ' ] || fail "not only people's folders are left: $(cat "$w/left")"
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps
echo "moved beside Hearth OS on Debian and back three times (twice from Debian, once from the stick): people, passwords, files, games, apps, networks, printers and Bluetooth there; Debian started after every step with every file as it was, and first until 'keep'; the partitions and the file system the same after; a home server, a sleeping Debian and a full drive refused with nothing written"
