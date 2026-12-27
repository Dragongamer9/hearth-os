#!/usr/bin/env python3
"""The move's own pages in a PC that moved here from Hearth OS on Debian, with a screen, a controller and a finger (docs/mockups/move-from-debian: 3 and 4): "Keep using this one"
really makes this one start first; with people's files gone the page says so instead of the sign-in, nobody gets in, and "Start the Hearth from before"
starts Debian. Also used by moved_server.py ("Go back").   moved_pages.py DISK VARS PASSWORD HANDS"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

SHELL = '/usr/share/nimbus/desktop/shell'


def as_sam(pc, cmd, wait=20):
    e = 'export LANG=C.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/sam DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; '
    return pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' sam" % (wait, (e + cmd).replace("'", "'\\''")), wait + 20)


def said_by(pc, page):
    """The page's own state: "card" (as sam) or "missing" (as the login screen's account)."""
    if page == 'card':
        t = as_sam(pc, 'quickshell ipc --any-display -p %s call move state' % SHELL)
    else:
        t = pc.run("d=$(ls -d /run/user/*/ | head -1); su -s /bin/sh -c \"LANG=C.UTF-8 XDG_RUNTIME_DIR=$d quickshell ipc --any-display -p /usr/share/hearth/files-missing call missing state\" greeter")
    s = [x for x in t[0].split('\n') if x.startswith('{')]
    try:
        return json.loads(s[-1]) if s else {}
    except ValueError:
        return {}


class Hands:
    """A pretend controller and a pretend finger, plugged into the virtual PC (install/test/hands.rs, on its second drive)."""

    def __init__(self, pc):
        self.pc = pc
        t = pc.run('cp /dev/vdb /run/hands && chmod 755 /run/hands && mkfifo /run/pad.in /run/finger.in && { /run/hands pad < /run/pad.in > /run/pad.out 2>&1 & exec 8> /run/pad.in; '
                   '/run/hands touch < /run/finger.in > /run/finger.out 2>&1 & exec 9> /run/finger.in; sleep 4; cat /run/pad.out /run/finger.out; }')[0]
        check('a pretend controller and a pretend finger are there', t.count('ready') == 2, t)

    def pad(self, *buttons):
        for b in buttons:
            self.pc.run('echo "%s 80" >&8' % b)
            time.sleep(0.9)

    def finger(self, page, name):
        """Taps the button called that, where the page says it is."""
        spot = next((s for s in said_by(self.pc, page).get('spots', []) if s[0] == name), None)
        if check('%s is on the page' % name, spot):
            self.pc.run('echo "%d %d 80" >&9' % (spot[1] * 32767, spot[2] * 32767))
            time.sleep(1)


def card(pc, want, limit):
    """Until the card's own state (s) is what's wanted."""
    end, t = time.time() + limit, ('', 1)
    while time.time() < end:
        t = as_sam(pc, 'quickshell ipc --any-display -p %s call move state' % SHELL)
        s = [x for x in t[0].split('\n') if x.startswith('{')]
        try:
            if s and eval(want, {'s': json.loads(s[-1])}):
                return True
        except ValueError:
            pass
        time.sleep(1)
    say('the card says: ' + t[0][-500:])
    return False


def key(pc, *keys):
    for k in keys:
        pc.key(k)
        time.sleep(0.6)


def debian_again(pc):
    """"Go back" on the card, as somebody presses it: this very PC starts Debian."""
    as_sam(pc, 'quickshell ipc --any-display -p %s call move ask keep' % SHELL)
    check('the card again', card(pc, "s['page'] == 'keep'", 20))
    key(pc, 'left')
    check('Go back is marked', card(pc, "s['focus'] == 'Go back'", 10))
    key(pc, 'ret')
    check('"Go back" restarts into Hearth OS on Debian', pc.said('DEBIAN-STARTED', 200), pc.console()[-900:])
    stop(pc)


def stop(pc):
    try:
        pc.p.wait(60)
    except Exception:
        pc.p.kill()
        pc.p.wait()


def sign_in(pc, password):
    if not check('to the sign-in', pc.until('ls /run/user/*/hearth-greeter-ready', 150), pc.run('tail -20 /run/log/login.log')[0]):
        return False
    time.sleep(3)
    pc.type(password)
    pc.key('ret')
    up = check('signed in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180), pc.run('tail -30 /home/sam/.local/share/nimbus/session.log')[0])
    # Steam that came from Debian has its command by now (services/user/steam.service), and Debian's own menu entry starts it
    check('Steam from Debian can be started here', pc.until('[ -L /home/sam/.local/bin/steam ]', 30) and '/usr/games/steam' in pc.run('cat /home/sam/.local/share/applications/steam.desktop')[0] and pc.run('[ -x /usr/games/steam ]')[1] == 0, pc.run('ls -la /home/sam/.local/bin /home/sam/.steam')[0])
    return up


def missing_page(pc):
    """The shell and the page, after a restart."""
    time.sleep(25)          # (the shell from before the restart isn't the one to ask)
    if not check('it starts again', pc.listen()):
        return False
    good = check('the page for it comes up instead of the sign-in', pc.until('ls /run/user/*/hearth-greeter-ready', 150) and pc.run('pgrep -af files-missing')[1] == 0, pc.run('ps -eo args | grep -i quickshell; cat /run/hearth/home-missing; tail -20 /run/log/greeter.log')[0])
    time.sleep(3)
    return good


def main():
    disk, vars_, password, hands = sys.argv[1:5]
    pc = Pc('pages', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + vars_], [disk, hands], gl=os.path.exists('/dev/dri/renderD128'), memory=6144)
    if check('the new Hearth starts, and its shell answers', pc.listen()) and sign_in(pc, password):
        check('it asks: keep this one, or go back; Look around first is marked', card(pc, "s['page'] == 'keep' and s['focus'] == 'Look around first'", 60))
        pc.picture('hearth-scratch-moved-keep')
        check('Debian starts first until then', '"first":false' in pc.run('hearth-move status')[0], pc.run('hearth-move status'))
        h = Hands(pc)
        h.finger('card', 'Look around first')
        check('a finger on Look around first: the desktop, and nothing is chosen', card(pc, "s['page'] == ''", 20) and '"first":false' in pc.run('hearth-move status')[0])
        say('asked for again: %s' % (as_sam(pc, 'quickshell ipc --any-display -p %s call move ask keep' % SHELL),))
        card(pc, "s['page'] == 'keep' and s['focus'] == 'Look around first'", 20)
        h.pad('left', 'left')
        check('the controller goes to Keep using this one', card(pc, "s['focus'] == 'Keep using this one'", 10))
        h.pad('a')
        check('kept with it, without a password, and said', card(pc, "s['page'] == 'kept' and s['kept']", 40))
        check('this one starts first now', '"first":true' in pc.run('hearth-move status')[0], pc.run('hearth-move status'))
        key(pc, 'ret')
        check('and the desktop', card(pc, "s['page'] == ''", 20))
        t = as_sam(pc, 'pkexec --disable-internal-agent /bin/hearth-move restore sam/x </dev/null; pkexec --disable-internal-agent /bin/hearth-move undo </dev/null')
        check('anything more of it asks for a password', 'result' not in t[0] and t[1] != 0, t)
        # their files are gone: the note says a part of the drive that isn't there
        pc.run("cp /data/system/home.json /data/system/home.kept; sed -i -E 's/(\"uuid\": ?\")[0-9a-f]{8}/\\100000000/' /data/system/home.json; sync; cat /data/system/home.json")
        pc.run('reboot', 5)
        if missing_page(pc):
            pc.picture('hearth-scratch-files-missing')
            s = said_by(pc, 'missing')
            check('it says why', "isn't there" in s.get('why', '') and s.get('fits'), s)
            Hands(pc).finger('missing', 'Restart and try again')
            if missing_page(pc):
                check('a finger on Restart and try again did that, and it still says so', int(float(pc.run('cat /proc/uptime')[0].split()[0] or 999)) < 200)
                h = Hands(pc)
                h.pad('right')
                check('the controller goes to Start the Hearth from before', said_by(pc, 'missing').get('at') == 1, said_by(pc, 'missing'))
                h.pad('a')
                time.sleep(4)
                if e := said_by(pc, 'missing').get('error'):
                    say('the page then: %s · %s' % (e, pc.run('grep "hearth-move back" -A4 /run/log/greeter.log')[0][-600:]))
                check('"Start the Hearth from before" starts Debian', pc.said('DEBIAN-STARTED', 200), pc.console()[-900:])
    stop(pc)
    print('moved pages: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
