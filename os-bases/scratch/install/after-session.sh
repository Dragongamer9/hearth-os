#!/usr/bin/env bash
# After somebody has signed in and used the new Hearth beside the released Hearth OS on Debian, without saying "keep": does Debian still open
# everything of theirs, with nothing lost? Every file that changed is named and looked at by Debian itself.   after-session.sh OUT IMAGE
. "$(dirname "$0")/vm.sh"; . "$(dirname "$0")/vm-move.sh"; . "$(dirname "$0")/real-setup.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
# (Debian keeps a copy of the small files as they are now, to compare with)
steps before "$here/install/as.py" "$w/theirs.sh" "$w/next-stick.py" < <(echo ". /run/test/theirs.sh; all_there /var/home/sam || exit 1; mkdir -p /var/lib/hearth-ci/was; cd /var/home/sam; find . -xdev -type f -size -20M ! -path './.cache/*' ! -path '*/steamapps/*' | cpio -pdm --quiet /var/lib/hearth-ci/was 2>/dev/null || tar cf - \$(find . -xdev -type f -size -20M ! -path './.cache/*' ! -path '*/steamapps/*' | tr '\n' ' ') | tar xf - -C /var/lib/hearth-ci/was; ls /var/lib/hearth-ci/was/.config | head; $stick_next")
deb as-before before
steps shell < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
from_stick as-move "$pc" shell "$v" || fail "the move"; has as-move MOVED
(cd "$w" && timeout 1500 python3 "$here/session/shared_home.py" "$pc" "$v" 'correct horse') 2>&1 | tee "$w/as-used.txt" | grep -aE "WRONG|BROWSER|^shared|copy" || true
grep -q '^shared home: everything worked' "$w/as-used.txt" || fail "using the new Hearth: $(grep -a WRONG "$w/as-used.txt" | cut -c1-400 | tr '\n' '|')"
cp "$w"/hearth-scratch-shared-*.png "$out/" 2>/dev/null || true
# what changed, looked at from the stick (a list of its own, so Debian stays next); then Debian opens each
steps list < <(echo 'hearth-move changed | jq -r ".changed[]" | sed "s/^/CHANGED: /"')
rm -f "$w/as-list.vars"; from_stick as-list "$pc" list "$w/as-list.vars" || fail "what changed"
said as-list | grep -ao 'CHANGED: .*' | cut -c10- > "$w/changed"; echo "$(wc -l < "$w/changed") files and folders changed"; [ -s "$w/changed" ] || fail "nothing changed at all: that can't be"
cat > "$w/after.sh" <<'S'
. /run/test/theirs.sh; h=/var/home/sam; b=$h/.local/share/nimbus/hearth-browser; bad=0
python3 /run/test/still-opens.py /run/test/changed $h /var/lib/hearth-ci/was || bad=1
s="$(python3 /run/test/as.py sam 'correct horse' secret-tool lookup app test) $(python3 /run/test/as.py sam 'correct horse' secret-tool lookup app two)"; [ "$s" = 'a saved word word two' ] && echo "AFTER keyring ok both passwords (one from each system)" || { echo "AFTER keyring LOST: $s"; bad=1; }
a="$(python3 /run/test/as.py sam 'correct horse' flatpak run fun.hearthos.Test 2>&1)"; case "$a" in *THE-APP-RUNS*) echo "AFTER flatpak ok" ;; *) echo "AFTER flatpak BROKEN $a"; bad=1 ;; esac
v="$(grep ^LastVersion $b/compatibility.ini)"; python3 /run/test/as.py sam 'correct horse' timeout 90 /usr/lib/hearth-browser/firefox/firefox --headless --profile $b --screenshot /tmp/shot2.png about:blank > /tmp/ff 2>&1; c=$?
t="$(python3 -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select value from moz_cookies where name=?', ('seen',)).fetchall())" $b/cookies.sqlite)"
[ $c = 0 ] && [ -s /tmp/shot2.png ] && [[ "$t" = *'on-debian'* ]] && echo "AFTER browser ok ($v before it was opened, $(grep ^LastVersion $b/compatibility.ini) after)" || { echo "AFTER browser BROKEN ($c, $v, $t) $(tail -2 /tmp/ff)"; bad=1; }
[ "$(cat $h/Documents/new.txt)" = 'written on the new one' ] && [ "$(cat $h/Documents/letter)" = 'Dear Mom' ] && echo "AFTER documents ok" || bad=1
# the services' add-ons it wrote: the same Debian's own desktop would write?
u="$(python3 /run/test/as.py sam 'correct horse' python3 -c '
import json, os, subprocess
p = json.loads(subprocess.run(["python3", "/usr/share/nimbus/desktop/shell/hearth-store-units", "show"], capture_output=True, text=True).stdout)
f = {k: os.path.expanduser("~/.config/systemd/user/%s.service.d/hearth-store.conf" % k) for k in p}
print("others:", [k for k in p if os.path.exists(f[k]) and open(f[k]).read() != p[k]], "same:", sum(os.path.exists(f[k]) and open(f[k]).read() == p[k] for k in p))' 2>&1 | tail -1)"
case "$u" in "others: [] same: "[1-9]*) echo "AFTER units ok the same as Debian's own ($u)" ;; *) echo "AFTER units look $u" ;; esac
echo "AFTER autostart $(ls $h/.config/autostart 2>/dev/null | tr '\n' ' ')"
[ $bad = 0 ]
S
steps after "$here/install/as.py" "$w/theirs.sh" "$here/install/test/still-opens.py" "$w/changed" < "$w/after.sh"
start_it as-after "$pc" after "$v" || true; said as-after | grep -ao 'AFTER.*' > "$w/after-list"; cat "$w/after-list"
# (what matters first: a run's notes hold only so much)
{ grep -aE 'LOST|BROKEN|AFTER-ALL|AFTER (keyring|flatpak|browser|documents|autostart|units)|; now|not on Debian' "$w/after-list"; echo "only new, and read: $(grep -a ' ok ' "$w/after-list" | wc -l)"; grep -a ' look ' "$w/after-list" | grep -av '/aurorae/' ; } | cut -c1-420 | head -70 | sed 's/%/%25/g' | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::notice title=People's files after the new Hearth was used::/"; echo
has as-after DEBIAN-STARTED; has as-after DEBIAN-STEPS-DONE
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "signed in to and used, then Debian again: $(grep -c ' ok' "$w/after-list") things looked at are fine there, none lost or broken; $(grep -c ' look ' "$w/after-list") more only listed"
