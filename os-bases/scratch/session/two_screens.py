#!/usr/bin/env python3
"""The first start's page, the sign-in and the installer on a PC with a cooler's little screen as well (tests.d/74-two-screens.sh): the window
manager draws into pretend screens inside a virtual PC, the little one listed first, and the big one there from the start, late, or
unplugged.   two_screens.py OUT"""
import importlib.machinery
import importlib.util
import json
import os
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [here, os.path.join(here, '../../../hosts/linux/desktop/shell')]
from hearth_main_screen import is_cooler  # noqa: E402
from pc import Pc, check, fails, say  # noqa: E402

# ---- the rule, with screens as wlr-randr lists them on the owner's desktop PC: the cooler's first
load = importlib.machinery.SourceFileLoader('stage_screens', os.path.join(here, 'hearth-stage-screens'))
stage = importlib.util.module_from_spec(importlib.util.spec_from_loader('stage_screens', load))
load.exec_module(stage)
lcd = lambda on: {'name': 'DP-3', 'model': 'Nautilus LCD', 'description': 'Corsair Nautilus LCD (DP-3)', 'enabled': on}
tv = lambda on: {'name': 'HDMI-A-1', 'model': '55R635', 'description': 'TCL 55R635 (HDMI-A-1)', 'enabled': on}
for what, screens, want in (('both on', [lcd(True), tv(True)], ['--output', 'DP-3', '--off']), ('put right already', [lcd(False), tv(True)], []), ('only the little one', [lcd(True)], []),
                            ('the big one unplugged', [lcd(False)], ['--output', 'DP-3', '--on']), ('the big one came late and is off', [lcd(True), tv(False)], ['--output', 'HDMI-A-1', '--on', '--output', 'DP-3', '--off']),
                            ('no cooler\'s', [tv(True), dict(tv(True), name='DP-1')], []), ('nothing yet', [], [])):
    check('the rule: ' + what, stage.plan(screens, is_cooler) == want, stage.plan(screens, is_cooler))

pc = Pc('two', ['-kernel', sys.argv[1] + '/bzImage', '-initrd', sys.argv[1] + '/initramfs.cpio.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before', '-no-reboot'], [], gl=False, memory=8192)
if not check('it starts', pc.listen()):
    print(open('console-two.log', errors='replace').read()[-3000:])
    sys.exit(1)
pc.until('[ -e /run/hearth/started-ok ]', 150)
pc.run('''mkdir -p /run/t/c && cp /usr/share/hearth/stage/* /run/t/c/ && chown -R greeter: /run/t && chmod 700 /run/t
sed -i 's#<keyboard>#<keyboard><keybind key="W-F1"><action name="VirtualOutputAdd" output_name="TV"/></keybind><keybind key="W-F2"><action name="VirtualOutputRemove" output_name="TV"/></keybind>#' /run/t/c/rc.xml; systemctl stop login''')
time.sleep(3)
E = 'export XDG_RUNTIME_DIR=/run/t HOME=/run/t PATH=/usr/bin:/bin WAYLAND_DISPLAY=$(ls /run/t 2>/dev/null | grep -x "wayland-[0-9]*" | head -1); '


def su(cmd):
    return "su -s /bin/sh -c '%s' greeter" % ((E + cmd).replace("'", "'\\''"))


def screens():
    try:
        return {s['name']: bool(s['enabled']) for s in json.loads(pc.run(su('wlr-randr --json'))[0])}
    except ValueError:
        return {}


def comes(want, limit=20):
    end = time.time() + limit
    while time.time() < end and screens() != want:
        time.sleep(1)
    return screens() == want


def page_on(name):
    """Something is drawn on this screen: over eight colours in its own picture."""
    for _ in range(25):
        t = pc.run(su('grim -o %s -t ppm - 2>/dev/null' % name) + " | python3 -c 'import sys; d=sys.stdin.buffer.read(); print(len(set(d[i:i+3] for i in range(60, len(d)-3, 303))), d[:16].split(b\"\\n\")[1:2])'", 30)[0]
        if t.split() and t.split()[0].isdigit() and int(t.split()[0]) > 8:
            say('  %s: %s' % (name, t))
            return True
        time.sleep(1.5)
    say('  %s: %s' % (name, t))
    return False


PAGES = (('the first start\'s page', '/usr/share/hearth/first-start'), ('the sign-in', '/usr/share/hearth/greeter'), ('the installer\'s empty screen', ''))
for page, folder in PAGES:
    if folder:
        prog = 'HEARTH_GREETER_DIR=%s HEARTH_GREETER_COMPOSITOR=/usr/libexec/hearth/hearth-stage exec /usr/libexec/nimbus/hearth-greeter' % folder
    else:
        prog = 'exec dbus-run-session -- /usr/libexec/hearth/hearth-stage -- sleep 1000'

    def start(n):
        pc.run('pkill -u greeter; sleep 2; rm -f /run/t/wayland-*')
        pc.run(su('unset WAYLAND_DISPLAY; export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=%d WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 QT_QUICK_BACKEND=software LIBGL_ALWAYS_SOFTWARE=1 HEARTH_TEST_COOLER=HEADLESS-1 HEARTH_STAGE_CONFIG=/run/t/c; %s' % (n, prog)) + ' >/run/t.log 2>&1 &')
        return pc.until('ls /run/t/wayland-0', 20)

    log = lambda: pc.run('tail -25 /run/t.log')[0][-1500:] + ' ' + str(screens())
    start(2)
    check('%s: the little screen, listed first, is off, and the big one on' % page, comes({'HEADLESS-1': False, 'HEADLESS-2': True}), log())
    if folder:
        check('%s is on the big one' % page, page_on('HEADLESS-2'), log())
    start(1)
    time.sleep(6)
    check('%s: with only the little screen, that one is on' % page, comes({'HEADLESS-1': True}), log())
    if folder:
        check('%s can be seen there' % page, page_on('HEADLESS-1'), log())
    time.sleep(10)
    pc.run(su('wtype -M logo -k F1 -m logo'))
    check('%s: a big one that comes late takes over' % page, comes({'HEADLESS-1': False, 'TV': True}), log())
    if folder:
        check('%s moved to it' % page, page_on('TV'), log())
    pc.run(su('wtype -M logo -k F2 -m logo'))
    check('%s: the big one unplugged, the little one is on again' % page, comes({'HEADLESS-1': True}), log())
    if folder:
        check('%s is there again' % page, page_on('HEADLESS-1'), log())
pc.run('pkill -u greeter')
time.sleep(2)
check('nothing is left following screens', pc.run('pgrep -f hearth-stage-screens')[1] != 0)
pc.p.kill()
print('two_screens: ' + ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
