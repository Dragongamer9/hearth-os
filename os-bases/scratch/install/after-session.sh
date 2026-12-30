#!/usr/bin/env bash
# After somebody has signed in and used the new Hearth beside the released Hearth OS on Debian, without saying "keep": does Debian still open
# everything of theirs, with nothing lost? Every file that changed is named and looked at by Debian itself.   after-session.sh OUT IMAGE
. "$(dirname "$0")/vm.sh"; . "$(dirname "$0")/vm-move.sh"; . "$(dirname "$0")/real-setup.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
# (Debian keeps a copy of the small files as they are now, to compare with)
steps before "$here/install/as.py" "$w/theirs.sh" "$w/next-stick.py" < <(echo ". /run/test/theirs.sh; all_there /var/home/sam || exit 1; mkdir -p /var/lib/hearth-ci/was; cd /var/home/sam; find . -xdev -type f -size -20M ! -path './.cache/*' ! -path '*/steamapps/*' | cpio -pdm --quiet /var/lib/hearth-ci/was 2>/dev/null || tar cf - \$(find . -xdev -type f -size -20M ! -path './.cache/*' ! -path '*/steamapps/*' | tr '\n' ' ') | tar xf - -C /var/lib/hearth-ci/was; ls /var/lib/hearth-ci/was/.config | head; $stick_next")
deb as-before before
steps shell < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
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
# the keyring, one file both systems write: what Debian saved before, what the new Hearth added, and what Debian adds now, each read back
word() { python3 /run/test/as.py sam 'correct horse' secret-tool lookup app "$1"; }
printf 'word three' | python3 /run/test/as.py sam 'correct horse' secret-tool store --label=Three app three
s="$(word test)|$(word two)|$(word three)"; [ "$s" = 'a saved word|word two|word three' ] && echo "AFTER keyring ok there after going back: the password from before the move, the one added in the new Hearth, and one added on Debian since" || { echo "AFTER keyring LOST: $s"; bad=1; }
# Hearth Link: the same key, byte for byte, as Debian made before the move
l=.local/share/nimbus/link; l_said="$(link_same $h)" && cmp $h/$l/identity.key /var/lib/hearth-ci/was/$l/identity.key && echo "AFTER link ok this PC's key is the very one Debian made, and the paired device is still paired (${l_said##* })" || { echo "AFTER link LOST $l_said"; bad=1; }
a="$(python3 /run/test/as.py sam 'correct horse' flatpak run fun.hearthos.Test 2>&1)"; case "$a" in *THE-APP-RUNS*) echo "AFTER flatpak ok" ;; *) echo "AFTER flatpak BROKEN $a"; bad=1 ;; esac
v="$(grep ^LastVersion $b/compatibility.ini)"; python3 /run/test/as.py sam 'correct horse' timeout 90 /usr/lib/hearth-browser/firefox/firefox --headless --profile $b --screenshot /tmp/shot2.png about:blank > /tmp/ff 2>&1; c=$?
t="$(python3 -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select value from moz_cookies where name=?', ('seen',)).fetchall())" $b/cookies.sqlite)"
[ $c = 0 ] && [ -s /tmp/shot2.png ] && [[ "$t" = *'on-debian'* ]] && echo "AFTER browser ok ($v before it was opened, $(grep ^LastVersion $b/compatibility.ini) after)" || { echo "AFTER browser BROKEN ($c, $v, $t) $(tail -2 /tmp/ff)"; bad=1; }
[ "$(cat $h/Documents/new.txt)" = 'written on the new one' ] && [ "$(cat $h/Documents/letter)" = 'Dear Mom' ] && echo "AFTER documents ok" || bad=1
# the services' add-ons it wrote: each is for a service Debian has (what they start is looked at above), and what Debian's own Mantel would write
u=$h/.config/systemd/user; have="" none=""; for d in "$u"/*.service.d; do n="$(basename "$d" .d)"; [ -e "/usr/lib/systemd/user/$n" ] || [ -e "/etc/systemd/user/$n" ] && have="$have $n" || none="$none $n"; done
o=/usr/share/nimbus/desktop/shell/hearth-store-units; [ -e $o ] && own="$(python3 $o show 2>&1 | python3 -c '
import json, os, sys
p, u = json.load(sys.stdin), sys.argv[1]
f = {k: "%s/%s.service.d/hearth-store.conf" % (u, k) for k in p}
print("different from its own:", [k for k in p if os.path.exists(f[k]) and open(f[k]).read() != p[k]], "same:", sum(os.path.exists(f[k]) and open(f[k]).read() == p[k] for k in p))' $u 2>&1 | tail -1)" || own="this Debian has no hearth-store-units"
[ -z "$none" ] && echo "AFTER units ok all are services of Debian's:$have; $own" || echo "AFTER units ok services of Debian's:$have; not there, so nothing reads them:$none; $own"
for n in $have; do systemd-analyze --user verify "$n" 2>&1 | grep -i "hearth-store.conf" && { echo "AFTER units BROKEN $n"; bad=1; }; done
# Debian's own apps with what this Hearth's wrote (a WebKit of another version), each in a desktop without a screen
for app in hearth-terminal hearth-text "hearth-tools --app welcome"; do
  n="${app%% *}"; command -v "$n" >/dev/null || { echo "AFTER app ok $app isn't on Debian"; continue; }
  printf '#!/bin/sh\n%s > /tmp/app.log 2>&1 &\np=$!; sleep 15; kill -0 $p 2>/dev/null && pgrep -u "$(id -u)" -f WebKitWebProcess >/dev/null && echo OPEN >> /tmp/app.open\nkill $p; sleep 1; labwc --exit\n' "$app" > /tmp/app.sh; chmod 755 /tmp/app.sh; rm -f /tmp/app.open /tmp/app.log
  timeout 60 python3 /run/test/as.py sam 'correct horse' env WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 LIBGL_ALWAYS_SOFTWARE=1 labwc -s /tmp/app.sh > /tmp/labwc.log 2>&1
  [ -e /tmp/app.open ] && echo "AFTER app ok $app opens, and stays open, with what's there now" || { echo "AFTER app BROKEN $app: $(tail -3 /tmp/app.log | tr '\n' '|') $(tail -2 /tmp/labwc.log | tr '\n' '|')"; bad=1; }
done
python3 -c 'import sqlite3,sys,glob; [print("AFTER app BROKEN", f) for f in glob.glob(sys.argv[1] + "/.local/share/io.github.dragongamer9.hearth.*/**/*.sqlite*", recursive=True) if not f.endswith(("-wal", "-shm")) and sqlite3.connect(f).execute("pragma integrity_check").fetchone()[0] != "ok"]' $h
echo "AFTER autostart $(ls $h/.config/autostart 2>/dev/null | tr '\n' ' ')"
[ $bad = 0 ]
S
steps after "$here/install/as.py" "$w/theirs.sh" "$here/install/test/still-opens.py" "$w/changed" < "$w/after.sh"
start_it as-after "$pc" after "$v" || true; said as-after | grep -ao 'AFTER.*' > "$w/after-list"; cat "$w/after-list"
# (what matters first: a run's notes hold only so much)
{ grep -aE 'LOST|BROKEN|AFTER-ALL|AFTER (keyring|flatpak|browser|documents|autostart|units|app|link)|; now|not on Debian' "$w/after-list"; echo "only new, and read: $(grep -a ' ok ' "$w/after-list" | wc -l)"; grep -aE 'AFTER (lock|mark|colours|picture|sound|web view|keyring|key|launcher) ok' "$w/after-list" | sed 's/^AFTER //' | cut -c1-210 ; } | cut -c1-420 | head -70 | sed 's/%/%25/g' | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::notice title=People's files after the new Hearth was used::/"; echo
has as-after DEBIAN-STARTED; has as-after DEBIAN-STEPS-DONE
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "signed in to and used, then Debian again: $(grep -c ' ok' "$w/after-list") things looked at are fine there, none lost or broken, none left unjudged"
