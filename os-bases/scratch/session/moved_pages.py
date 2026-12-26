#!/usr/bin/env python3
"""The move's own pages in a PC that moved here from Hearth OS on Debian, with a screen and real keys (docs/mockups/move-from-debian: 3 and 4): "Keep using this one"
really makes this one start first; with people's files gone the page says so instead of the sign-in, nobody gets in, and "Start the Hearth from before"
starts Debian. Also used by moved_server.py ("Go back").   moved_pages.py DISK VARS PASSWORD"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

SHELL = '/usr/share/nimbus/desktop/shell'


def as_sam(pc, cmd, wait=20):
    e = 'export XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/sam DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; '
    return pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' sam" % (wait, (e + cmd).replace("'", "'\\''")), wait + 20)


def card(pc, want, limit):
    """Until the card's own state (s) is what's wanted."""
    end, t = time.time() + limit, ('', 1)
    while time.time() < end:
        t = as_sam(pc, 'quickshell ipc -p %s call move state' % SHELL)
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
    as_sam(pc, 'quickshell ipc -p %s call move show keep' % SHELL)
    check('the card again', card(pc, "s['page'] == 'keep'", 20))
    key(pc, 'left')
    check('Go back is marked', card(pc, "s['focus'] == 'Go back'", 10))
    key(pc, 'ret')
    check('"Go back" restarts into Hearth OS on Debian', pc.said('DEBIAN-STARTED', 200) or pc.said('DESKTOP-SETTINGS-WRITTEN', 5), pc.console()[-900:])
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
    return check('signed in, and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 180), pc.run('tail -30 /home/sam/.local/share/nimbus/session.log')[0])


def main():
    disk, vars_, password = sys.argv[1:4]
    pc = Pc('pages', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + vars_], [disk], gl=os.path.exists('/dev/dri/renderD128'), memory=6144)
    if check('the new Hearth starts, and its shell answers', pc.listen()) and sign_in(pc, password):
        check('it asks: keep this one, or go back; Look around first is marked', card(pc, "s['page'] == 'keep' and s['focus'] == 'Look around first'", 60))
        pc.picture('hearth-scratch-moved-keep')
        check('Debian starts first until then', '"first":false' in pc.run('hearth-move status')[0], pc.run('hearth-move status'))
        key(pc, 'left', 'left')
        check('Keep is marked', card(pc, "s['focus'] == 'Keep using this one'", 10))
        key(pc, 'ret')
        check('kept, without a password, and said', card(pc, "s['page'] == 'kept' and s['kept']", 40))
        check('this one starts first now', '"first":true' in pc.run('hearth-move status')[0], pc.run('hearth-move status'))
        key(pc, 'ret')
        check('and the desktop', card(pc, "s['page'] == ''", 20))
        t = as_sam(pc, 'pkexec --disable-internal-agent /bin/hearth-move restore sam/x </dev/null; pkexec --disable-internal-agent /bin/hearth-move undo </dev/null')
        check('anything more of it asks for a password', 'result' not in t[0] and t[1] != 0, t)
        # their files are gone: the note says a part of the drive that isn't there
        pc.run("cp /data/system/home.json /data/system/home.kept; sed -i -E 's/(\"uuid\": ?\")[0-9a-f]{8}/\\100000000/' /data/system/home.json; sync; cat /data/system/home.json")
        pc.run('reboot', 5)
        time.sleep(25)          # (the shell from before the restart isn't the one to ask)
        again = check('it starts again', pc.listen())
        if again and check('the page for it comes up instead of the sign-in', pc.until('ls /run/user/*/hearth-greeter-ready', 150) and pc.run('pgrep -af files-missing')[1] == 0, pc.run('ps -eo args | grep -i quickshell; cat /run/hearth/home-missing; tail -20 /run/log/greeter.log')[0]):
            time.sleep(3)
            pc.picture('hearth-scratch-files-missing')
            t = pc.run("d=$(ls -d /run/user/*/ | head -1); su -s /bin/sh -c \"XDG_RUNTIME_DIR=$d quickshell ipc -p /usr/share/hearth/files-missing call missing state\" greeter; ls -la /home")
            check('it says why', "isn't there" in t[0] and '"fits":true' in t[0], t)
            key(pc, 'right', 'ret')
            check('"Start the Hearth from before" starts Debian', pc.said('DEBIAN-STARTED', 200) or pc.said('DESKTOP-SETTINGS-WRITTEN', 5), pc.console()[-900:])
    stop(pc)
    print('moved pages: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
