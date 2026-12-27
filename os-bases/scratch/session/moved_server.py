#!/usr/bin/env python3
"""A home server that moved here from Hearth OS on Debian is signed in to, with a screen (tests.d/87-*): its server in a container comes back by itself, with what
it kept on Debian.   moved_server.py DISK VARS PASSWORD KDF"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from moved_pages import card, debian_again, key  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, PASSWORD, KDF = sys.argv[1:5]
pc = Pc('moved', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK],
        gl=os.path.exists('/dev/dri/renderD128'), memory=6144)
STATE = 'hearth-move finish --state'
LOG = 'tail -25 /run/log/server-finish.log; ' + STATE


def end():
    pc.run('sync; poweroff', 5)
    try:
        pc.p.wait(150)
    except Exception:
        check('it turns off', False)
        pc.p.kill()
    print('moved server: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if not check('the new Hearth starts, and its shell answers', pc.listen()):
    print(open('console-moved.log', errors='replace').read()[-4000:])
    pc.p.kill()
    sys.exit(1)
check('to the sign-in', pc.until('ls /run/user/*/hearth-greeter-ready', 150), pc.run('tail -20 /run/log/login.log')[0])
check('Podman is got before anybody signs in', pc.until(STATE + ' | grep -q \'"id":"podman","state":"ready"\'', 200, 3), pc.run(LOG)[0])
check('and the server says it waits for that', pc.until(STATE + ' | grep -q "signed in"', 60, 2), pc.run(LOG)[0])
pc.type(PASSWORD)
pc.key('ret')
if not check('the password from Debian signs in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180), pc.run('tail -30 /home/sam/.local/share/nimbus/session.log')[0]):
    end()
check('the card asks: keep this one, or go back; Look around first is marked', card(pc, "s['page'] == 'keep' and s['focus'] == 'Look around first'", 60))
pc.picture('hearth-scratch-moved-keep')
key(pc, 'esc')
check('then how far the home server is (or nothing, when all of it is there)', card(pc, "s['page'] == 'finish' or (s['page'] == '' and not s['busy'])", 30))
pc.picture('hearth-scratch-moved-finish')
key(pc, 'esc')
check('and it goes away', card(pc, "s['page'] == ''", 20))
check('Vaultwarden is got again by itself', pc.until(STATE + ' | grep -q \'"id":"oss:vaultwarden","state":"ready"\'', 600, 4), pc.run(LOG)[0])
check('every step is done', pc.until(STATE + ' | grep -q \'"done":true\'', 90, 3), pc.run(LOG)[0])
if check('and it answers', pc.until('curl -fsS -m 4 -o /dev/null http://127.0.0.1:8222/alive', 200, 3), pc.run('tail -30 /home/sam/.local/state/hearth/log/hearth-vaultwarden.log; ' + LOG)[0]):
    a = pc.run('curl -fsS -m 8 -H "Content-Type: application/json" -d \'{"email": "sam@example.test"}\' http://127.0.0.1:8222/identity/accounts/prelogin')
    check('with the account Debian\'s had, as it was there', re.search(r'"kdfIterations": ?%s\b' % KDF, a[0]), a)
    a = pc.run('curl -fsS -m 8 -H "Content-Type: application/json" -d \'{"email": "nobody@example.test"}\' http://127.0.0.1:8222/identity/accounts/prelogin')
    check('(somebody it doesn\'t know gets another answer)', 'kdfIterations' in a[0] and KDF not in a[0], a)
l = pc.run(STATE)[0]
check('the page says it is on, with its data', '"title":"Vaultwarden"' in l and '"value":"On"' in l, l)
m = pc.run('grep " /home/sam/" /proc/mounts')
own = [f for f in ('.local/share/hearth/vaultwarden', '.local/share/hearth/containers', '.local/state/nimbus') if re.search(r' /home/sam/%s btrfs \S*subvol=/hearth-server ' % re.escape(f), m[0])]
check('its data and Podman\'s store are this Hearth\'s own copy', len(own) == 3, (own, m))
o = pc.run('ss -Hltn 2>/dev/null || cat /proc/net/tcp')
check('the vault is only open to this PC and your own devices', not re.search(r'(0\.0\.0\.0|\*|\[::\]):8222\b|00000000:201E', o[0]), o)
pc.picture('hearth-scratch-moved-server')
debian_again(pc)
print('moved server: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
