#!/usr/bin/env python3
"""Jellyfin in a PC that moved here from Hearth OS on Debian (tests.d/92-home-server-jellyfin.sh).   moved_jellyfin.py DISK VARS PASSWORD THEIR_PASSWORD"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from moved_pages import card, debian_again, key, sign_in  # noqa: E402
from pc import Pc, check, fails  # noqa: E402

DISK, VARS, PASSWORD, WORD = sys.argv[1:5]
U = 'http://127.0.0.1:8096'
WHO = 'Authorization: MediaBrowser Client="test", Device="test2", DeviceId="test2", Version="1"'
STATE = 'hearth-move finish --state'
pc = Pc('jelly', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], gl=os.path.exists('/dev/dri/renderD128'), memory=6144)
LOG = 'tail -20 /run/log/server-finish.log; %s; systemctl status hearth-jellyfin; tail -n 25 /run/log/hearth-jellyfin.log' % STATE
if check('the new Hearth starts, and its shell answers', pc.listen()):
    check('Jellyfin answers before anybody signs in', pc.until('curl -fsS -m 4 -o /dev/null %s/System/Info/Public' % U, 300, 4), pc.run(LOG)[0])
    check('it is sam\'s, not root\'s', pc.run('ps -o user= -p $(pgrep -f apps/jellyfin | head -1)')[0].strip() == 'sam')
    # (while it starts, Jellyfin answers with a small server of its own first, and closes that before the real one is there)
    pc.until('[ "$(curl -fsS -m 4 %s/health)" = Healthy ] && sleep 5 && [ "$(curl -fsS -m 4 %s/health)" = Healthy ]' % (U, U), 240, 3)
    a = pc.run("curl -fsS -m 30 -H '%s' -H 'Content-Type: application/json' -d '%s' %s/Users/AuthenticateByName" % (WHO, json.dumps({'Username': 'sam', 'Pw': WORD}), U))
    m = re.search(r'"AccessToken":"(\w+)"', a[0])
    if check('it lets the account from Debian in', m, a[0][-400:]):
        a = pc.run("curl -fsS -m 30 -H '%s, Token=\"%s\"' '%s/Items?recursive=true&includeItemTypes=Movie'" % (WHO, m[1], U))
        check('with the film from before in its library', 'A Small Film' in a[0], a[0][-400:])
        i = re.search(r'"Id":"(\w+)"', a[0])
        a = pc.run("curl -fsS -m 60 -H '%s, Token=\"%s\"' '%s/Videos/%s/stream?static=true' | sha256sum; sha256sum < '/home/sam/Films/A Small Film (2020)/A Small Film (2020).mkv'" % (WHO, m[1], U, i and i[1]))
        s = [x.split()[0] for x in a[0].split('\n') if x.strip()]
        check('and it plays: the very same film', len(s) == 2 and s[0] == s[1], a)
    l = pc.run(STATE)[0]
    check('the page says it is on, with its library', '"title":"Jellyfin"' in l and '"text":"With its library"' in l and '"value":"On"' in l, l)
    if sign_in(pc, PASSWORD):
        check('nothing is left to do: only "keep or go back" is asked', card(pc, "s['page'] == 'keep'", 60))
        key(pc, 'esc')
        check('and then the desktop', card(pc, "s['page'] == ''", 20))
        debian_again(pc)
if pc.p.poll() is None:
    pc.p.kill()
print('moved jellyfin: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
