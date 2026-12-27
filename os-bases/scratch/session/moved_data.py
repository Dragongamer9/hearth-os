#!/usr/bin/env python3
"""A home server's apps with databases in a PC that moved here from Hearth OS on Debian (tests.d/91-home-server-databases.sh): Nextcloud and Immich
answer with the account and the file from before.   moved_data.py DISK VARS PASSWORD THEIR_PASSWORD PHOTO_ID PHOTO_SHA256"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from moved_pages import card, debian_again, key, sign_in  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, PASSWORD, WORD, PHOTO, SUM = sys.argv[1:7]
STATE = 'hearth-move finish --state'
pc = Pc('data', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], gl=os.path.exists('/dev/dri/renderD128'), memory=7168)
LOG = 'tail -25 /run/log/server-finish.log; %s; tail -n 15 /home/sam/.local/state/hearth/log/hearth-nextcloud.log /home/sam/.local/state/hearth/log/hearth-app@*.log; df -h /data | tail -1' % STATE


def ready(what, limit):
    return pc.until(STATE + ' | grep -q \'"id":"%s","state":"ready"\'' % what, limit, 4)


if check('the new Hearth starts, and its shell answers', pc.listen()) and sign_in(pc, PASSWORD):
    check('the card first', card(pc, "s['page'] == 'keep'", 60))
    key(pc, 'esc')
    check('then the home server\'s', card(pc, "s['page'] == 'finish'", 40))
    time.sleep(2)
    pc.picture('hearth-scratch-moved-finish')
    if check('Nextcloud is got again by itself', ready('oss:nextcloud', 1200), pc.run(LOG)[0]):
        check('it answers', pc.until('curl -fsS -m 5 http://127.0.0.1:8090/status.php | grep -q \'"installed":true\'', 300, 4), pc.run(LOG)[0])
        f = 'curl -fsS -m 30 -u "sam:%s" http://127.0.0.1:8090/remote.php/dav/files/sam/' % WORD
        a = pc.run(f + 'letter.txt')
        check('Nextcloud has the file from Debian, for the account from Debian', a[0].strip() == 'written on Debian', a)
        check('and takes a new one', pc.run('echo new > /run/new.txt; ' + f.replace('-m 30', '-m 30 -T /run/new.txt') + 'new.txt')[1] == 0 and pc.run(f + 'new.txt')[0].strip() == 'new')
        check('with its own password only', pc.run('curl -fsS -m 30 -u "sam:other" http://127.0.0.1:8090/remote.php/dav/files/sam/letter.txt')[1] != 0)
    if check('Immich is got again by itself', ready('app:immich', 1800), pc.run(LOG)[0]):
        check('it answers', pc.until('curl -fsS -m 5 -o /dev/null http://127.0.0.1:2283/api/server/ping', 420, 4), pc.run(LOG)[0])
        a = pc.run('curl -fsS -m 30 -H "Content-Type: application/json" -d \'%s\' http://127.0.0.1:2283/api/auth/login' % json.dumps({'email': 'sam@example.test', 'password': WORD}))
        token = ''
        try:
            token = json.loads(a[0])['accessToken']
        except (ValueError, KeyError):
            pass
        check('Immich lets the account from Debian in', bool(token), a)
        a = pc.run('curl -fsS -m 60 -H "Authorization: Bearer %s" http://127.0.0.1:2283/api/assets/%s/original | sha256sum' % (token, PHOTO))
        check('with the photo from Debian, dot for dot', a[0].startswith(SUM), a)
    l = pc.run(STATE)[0]
    on = [x['title'] for x in json.loads(l or '{}').get('lines', []) if x['value'] == 'On' and x['text'] == 'With its data']
    check('the page says both are on, with their data', {'Nextcloud', 'Immich'} <= set(on), l)
    m = pc.run('grep " /home/sam/" /proc/mounts')[0]
    check('their data is this Hearth\'s own copy', all('/home/sam/%s btrfs' % x in m and 'hearth-server' in m for x in ('.local/share/hearth/nextcloud', 'Server\\040apps')), m)
    o = pc.run('cat /proc/net/tcp /proc/net/tcp6')[0]
    check('neither is open to the network', not any(x in o for x in (' 00000000:1F9A 00000000:0000 0A', ' 00000000:08EB 00000000:0000 0A', '00000000000000000000000000000000:1F9A', '00000000000000000000000000000000:08EB')), o[:600])
    card(pc, "s['page'] != 'keep'", 5)
    key(pc, 'esc')
    pc.picture('hearth-scratch-moved-data')
    debian_again(pc)
elif pc.p.poll() is None:
    pc.p.kill()
print('moved data: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
