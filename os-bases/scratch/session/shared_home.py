#!/usr/bin/env python3
"""A PC that moved here from Hearth OS on Debian is signed in to and used once, with a screen (install/after-session.sh): what this system writes in
the folders both systems share.   shared_home.py DISK VARS PASSWORD"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, PASSWORD = sys.argv[1:4]
GL = os.path.exists('/dev/dri/renderD128')
pc = Pc('shared', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], gl=GL, memory=6144)


def as_sam(cmd, wait=50):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/sam; e=/proc/$(pgrep -u sam -x quickshell | head -1)/environ; for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_CURRENT_DESKTOP XDG_DATA_DIRS LANG; do x=$(tr "\\0" "\\n" < $e | grep "^$v="); [ -z "$x" ] || export "$x"; done; '
    return pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' sam" % (wait, (e + cmd).replace("'", "'\\''")), wait + 20)


def end():
    pc.run('sync; poweroff', 5)
    try:
        pc.p.wait(120)
    except Exception:
        check('it turns off', False)
        pc.p.kill()
    print('shared home: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if not check('the new Hearth starts, and its shell answers', pc.listen()):
    print(open('console-shared.log', errors='replace').read()[-4000:])
    pc.p.kill()
    sys.exit(1)
check('to the sign-in', pc.until('ls /run/user/*/hearth-greeter-ready', 150), pc.run('tail -20 /run/log/login.log')[0])
check('people\'s folders are Debian\'s', pc.run('grep " /home btrfs" /proc/mounts && hearth-move status')[1] == 0, pc.run('cat /proc/mounts | grep home')[0])
say('the first start took: ' + pc.run('grep -i "copy\\|own cop" /run/log/hearth-init.log; cat /run/log/start-times | tail -3')[0])
time.sleep(4)
pc.type(PASSWORD)
pc.key('ret')
if not check('the password from Debian signs in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180), pc.run('tail -30 /home/sam/.local/share/nimbus/session.log')[0]):
    end()
time.sleep(45)
pc.picture('hearth-scratch-shared-desktop')
pc.key('esc')
s = as_sam('secret-tool lookup app test')
check('the password saved on Debian is there', 'a saved word' in s[0], s)
check('and one more is saved', as_sam('printf "word two" | secret-tool store --label=Two app two')[1] == 0)
f = as_sam('flatpak run fun.hearthos.Test')
check('the Flatpak app from Debian runs', 'THE-APP-RUNS' in f[0], f)
for app in ('hearth-settings-app', 'hearth-files-app', 'hearth-notes-app', 'hearth-text', 'hearth-store-app', 'hearth-terminal'):
    as_sam('nohup %s >/dev/null 2>&1 & sleep 9; pkill -u sam -f %s; true' % (app, app))
v = '/usr/share/nimbus/desktop/shell/hearth-settings-values'
say('settings: ' + as_sam('python3 %s set a.stickyKeys on; python3 %s set a.stickyKeys off; hearth-browser --hearth-layout normal' % (v, v))[0][-300:])
as_sam('nohup hearth-browser about:blank >/dev/null 2>&1 & sleep 25; pkill -u sam -f hearth-browser/firefox; sleep 4; true', 60)
b = pc.run('grep ^LastVersion /home/sam/.local/share/nimbus/hearth-browser/compatibility.ini; python3 -c "import sqlite3; print(sqlite3.connect(\'file:/home/sam/.local/share/nimbus/hearth-browser/cookies.sqlite?immutable=1\', uri=True).execute(\'select value from moz_cookies\').fetchall())"')
check('the browser here has what Debian\'s remembered', 'on-debian' in b[0], b)
say('BROWSER-NEW ' + b[0].split('\n')[0])
pc.picture('hearth-scratch-shared-used')
i = as_sam('hearth-link id; cat /home/sam/.was-link; ps -o args= -C hearth-link')
say('Hearth Link: ' + i[0])
k = [x.strip() for x in i[0].split('\n') if x.strip().isalnum() and 50 < len(x.strip()) < 70]
check('Hearth Link has the key Debian made', len(k) == 2 and k[0] == k[1], i)
pc.run('echo "written on the new one" > /home/sam/Documents/new.txt; chown sam: /home/sam/Documents/new.txt')
end()
