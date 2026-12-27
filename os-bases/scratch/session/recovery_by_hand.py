#!/usr/bin/env python3
"""Hearth Recovery on the stick for a PC with Hearth OS from scratch, used by hand (docs/mockups/move-from-debian/5-recovery.png; tests.d/93-recovery-by-hand.sh):
picked in the stick's start menu, a tool with a finger, and "Put the system settings back" with a controller, for real.

  recovery_by_hand.py STICK DRIVE HANDS"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from moved_pages import Hands  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

STICK, DRIVE, HANDS = sys.argv[1:4]


def state(pc):
    t = pc.run('LANG=C.UTF-8 XDG_RUNTIME_DIR=/run/hearth/installer quickshell ipc --any-display -p /usr/share/hearth-recovery/ui call recovery state')
    s = [x for x in t[0].split('\n') if x.startswith('{')]
    try:
        return json.loads(s[-1]) if s else {}
    except ValueError:
        return {}


def want(pc, what, good, limit=20):
    end = time.time() + limit
    while time.time() < end:
        s = state(pc)
        if s and good(s):
            return check(what, True)
        time.sleep(1)
    return check(what, False, json.dumps(s)[:900])


def main():
    vars_ = 'recovery.fd'
    pc = Pc('recovery', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + vars_, '-no-reboot'], [STICK, HANDS, DRIVE], gl=False, memory=4096, typed=True)
    if not check('the stick asks what should start', pc.said('what should start', 90), pc.console()[-900:]):
        return pc
    time.sleep(1.5)
    for _ in range(2):
        pc.serial('\x1b[B')
        time.sleep(0.6)
    pc.serial('\r')
    if not (check('Repair the Hearth OS on this PC is picked', pc.said('picked: Repair the Hearth OS on this PC', 20)) and check('it starts', pc.listen())):
        return pc
    if not want(pc, 'Recovery is on the screen, and has looked at this PC', lambda s: s.get('board') and s.get('health') and s['health'].get('checks'), 150):
        say(pc.run('tail -30 /run/log/installer.log; hearth-recovery scan')[0][-2500:])
        return pc
    time.sleep(3)
    pc.picture('hearth-scratch-recovery')
    s = state(pc)
    say('it found: ' + '; '.join('%s %s (%s)' % (c['state'], c['title'], c.get('detail', '')) for c in s['health']['checks']))
    check('sam\'s files are there, it says, and nothing needs fixing', any(c['id'] == 'files' and c['state'] == 'ok' and 'Sam' in c.get('detail', '') for c in s['health']['checks']) and not s['health'].get('fix'), s['health'])
    h = Hands(pc)
    spot = next((x for x in s.get('spots', []) if x[0] == 'Start in Desktop Mode'), None)
    if check('Start in Desktop Mode is on the page', spot, s.get('spots')):
        pc.run('echo "%d %d 80" >&9' % (spot[1] * 32767, spot[2] * 32767))
        want(pc, 'a finger on it asks first', lambda s: s['screen'] == 'confirm' and 'Desktop Mode' in s['title'])
        h.pad('b')
        want(pc, 'and B goes back, with nothing done', lambda s: s['screen'] == 'home')
    for _ in range(12):
        s = state(pc)
        at = s['items'][s['sel']] if s.get('items') else ''
        if at == 'Put the system settings back':
            break
        i = s['items'].index('Put the system settings back')
        h.pad('down' if i // 2 > s['sel'] // 2 else 'up' if i // 2 < s['sel'] // 2 else 'right' if i > s['sel'] else 'left')
    check('the controller gets to Put the system settings back', at == 'Put the system settings back', s)
    pc.picture('hearth-scratch-recovery-tool')
    h.pad('a')
    want(pc, 'it asks first, and says a copy is kept', lambda s: s['screen'] == 'confirm' and 'A copy is kept' in s['body'])
    h.pad('a')
    want(pc, 'it does it and says so', lambda s: s['screen'] == 'done', 240)
    pc.picture('hearth-scratch-recovery-done')
    h.pad('a')
    try:
        pc.p.wait(90)
        check('Restart now restarts', True)
    except Exception:
        check('Restart now restarts', False, state(pc))
    return pc


p = main()
if p.p.poll() is None:
    p.p.kill()
print('recovery by hand: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
