#!/usr/bin/env python3
"""An ordinary day on the desktop, one part of it at a time, in a virtual PC (tests.d/34-qt-day.sh): a mouse, a keyboard, and
pictures to look at (hearth-scratch-day-PART-*.png). use.py goes over Mantel itself; this is what people do with a PC.

  day.py OUT DATA_DISK STICK files|work|looks|people|sleep|store|store-parts|store-bad|store-server|store-claude

files   copy, undo, trash and back, a zip, a USB stick put in and taken out, an AppImage
work    a page written, saved and printed, the web, screenshots, the network's cable, an app from the Hearth Store (a Flatpak)
looks   light and dark, with Hearth's own windows and somebody else's; 100 to 200 percent
people  a slip at the lock screen and the right password straight after, sleep, a second person
store, store-open, store-parts, store-bad, store-server   the Hearth Store's items (store_day.py)
store-home, store-home-apps, store-home-ai   Home server (home_day.py)
words   the name people read, seen at 100 and 150 percent, and in the Store's copies (words_day.py)"""
import os
import random
import re
import string
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from hand import Hand, fails, say  # noqa: E402
import hand  # noqa: E402

OUT, DISK, STICK, PART = sys.argv[1:5]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(10))
ME, HOME = 'chris', '/home/chris'
SHOT = 0
os.makedirs('pages', exist_ok=True)


def start(tag, more=None):
    """The PC turned on. more: a packed folder laid over its system.
    (DAY_VARS in the environment: DISK is a whole Hearth drive, started from by its firmware as a real PC is, with its settings in that file)"""
    first = OUT + '/initramfs.cpio.gz'
    if more:
        with open('first.gz', 'wb') as f:
            for p in (first, more):
                f.write(open(p, 'rb').read())
        first = 'first.gz'
    boot = ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + os.environ['DAY_VARS']] if os.environ.get('DAY_VARS') else [
        '-kernel', OUT + '/bzImage', '-initrd', first, '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1 hearth.desktop=before']
    return Hand(tag, (['-no-reboot'] if PART.startswith('store') and not os.environ.get('DAY_VARS') else []) + ['-qmp', 'unix:qmp.sock,server=on,wait=off', '-global', 'ICH9-LPC.disable_s3=0', '-device', 'qemu-xhci,id=x'] + boot,
                [DISK] + [d for d in os.environ.get('DAY_MORE', '').split() if d])


pc = start('day-' + PART, os.environ.get('DAY_OVER'))      # (DAY_OVER: a packed folder of things a part needs)


def check(what, good, more=''):
    """(all of what there is to say on one line, for the run's notes)"""
    return hand.check(what, good, str(more).replace('\n', ' | '))


def session(cmd, limit=60, who=ME, uid=1000):
    """Said as the person, with what their desktop's programs have around them. (what it said, its code)"""
    e = ('export HOME=/home/%s XDG_RUNTIME_DIR=/run/user/%d DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/%d/bus; e=/proc/$(pgrep -u %s -x quickshell | head -1)/environ; '
         'for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_CURRENT_DESKTOP XDG_DATA_DIRS LANG; do x=$(tr "\\0" "\\n" < $e | grep "^$v="); [ -z "$x" ] || export "$x"; done; ') % (who, uid, uid, who)
    return pc.run("timeout -k 3 %d su -s /bin/sh -c '%s' %s" % (limit, (e + cmd).replace("'", "'\\''"), who), limit + 20)


def opened(program, *args):
    """A program started in their session, left running."""
    return session('systemd-run --user --quiet /bin/sh -c "exec %s"' % ' '.join((program,) + args).replace('"', '\\"'))


def shot(name):
    global SHOT
    SHOT += 1
    pc.see('hearth-scratch-day-%s-%02d-%s' % (PART, SHOT, name))


def there(path, limit=10):
    return pc.until('[ -e "%s" ]' % path, limit)


def running(what, limit=15):
    return pc.until('pgrep -u %s -f "%s"' % (ME, what), limit)


def windows_closed():
    """Every window closed, the way Alt+F4 does it."""
    for _ in range(4):
        pc.key('alt-f4')
        time.sleep(0.8)


def menu_shown():
    return '"launcher":{"shown":true' in session('timeout 8 hearth-mantel-ipc call focus state')[0].replace(' ', '')


def by_name(word, first=None):
    """An app opened the way people do: the Windows key, its name, Enter."""
    pc.key('meta_l')
    time.sleep(2)
    if not menu_shown():        # (said here, not as an app that didn't open)
        time.sleep(4)
        t = session('timeout 8 hearth-mantel-ipc call focus state; echo "code $?"; ps -eo pid,stat,etimes,args --sort=-etimes | grep -E "[q]uickshell|[m]antel-ipc"; cat /proc/loadavg')[0]
        if not check('the Windows key opens the app menu', menu_shown(), t[-900:]):
            return
    pc.type(word)
    time.sleep(3)
    if first:
        shot(first)
    pc.key('ret')


def answered():
    """Mantel's questions for somebody new, answered with the keyboard."""
    end = time.time() + 100
    while time.time() < end:
        pc.see('pages/list')
        if pc.shows('Pick your browser'):
            pc.key('ret')
            time.sleep(2)
            return
        if pc.shows('Welcome & Tips'):      # (the first-run tour comes before it, and it waits for that)
            pc.key('alt-f4')
        time.sleep(5)


def mantel_said():
    t = pc.run('cat /run/user/1000/nimbus-shell.log', 60)[0]
    seen = {}
    for x in t.split('\n'):
        x = re.sub(r'\d{2,}', 'N', re.sub(r'\x1b\[[0-9;]*m', '', x).strip())
        if re.match(r'(WARN|ERROR)', x) and 'does not exist' not in x:
            seen[x] = seen.get(x, 0) + 1
    for x, n in sorted(seen.items(), key=lambda v: -v[1])[:60]:
        print('  MANTEL %dx %s' % (n, x[:300]), flush=True)


def finish():
    if pc.p.poll() is None:
        mantel_said()
        print(pc.run('dmesg | tail -15; tail -15 %s/.local/share/nimbus/session.log; ps -eo rss=,user=,args= --sort=-rss | cut -c1-120 | head -20' % HOME, 60)[0][-5000:], flush=True)
        pc.p.kill()
    print('day, %s: %s' % (PART, 'everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


pc.lost = finish


# ================================================================ files
def files():
    pc.key('meta_l-e')
    time.sleep(6)
    shot('home')
    check('AppData isn\'t shown in Files', pc.where('AppData') is None, session('cat ~/.hidden; python3 /usr/share/nimbus/desktop/shell/hearth-files list ~ | tr , ~ | tr "~" "\\n" | grep name')[0])
    pc.run("su -s /bin/sh -c 'mkdir -p ~/Documents/Letters; printf hello > ~/Documents/Letters/one.txt; printf \"a budget\" > ~/Documents/Budget.txt' " + ME)
    # by double clicks into Documents
    p = pc.where('Documents', left=pc.w * 0.2)
    if check('Documents is there', p is not None, pc.words[:300]):
        pc.click(p[0], p[1] - 50)
        pc.click(p[0], p[1] - 50)
        pc.key('ret')
        time.sleep(3)
    shot('documents')
    if not check('Files shows what\'s in Documents', pc.shows('Budget'), pc.words[:300]):
        return
    p = pc.where('Budget', left=pc.w * 0.2)
    if not p:
        return
    pc.click(p[0], p[1] - 40)
    pc.key('ctrl-c', 'ctrl-v')
    time.sleep(3)
    n = pc.run('ls %s/Documents' % HOME)[0]
    check('Ctrl+C and Ctrl+V make a copy', n.count('Budget') == 2, n)
    shot('copied')
    pc.key('ctrl-z')
    time.sleep(2)
    n = pc.run('ls %s/Documents' % HOME)[0]
    check('Ctrl+Z takes it back', n.count('Budget') == 1, n)
    pc.see('pages/list')
    p = pc.where('Budget', left=pc.w * 0.2)
    if p:
        pc.click(p[0], p[1] - 40, 'right')
        time.sleep(1.5)
        shot('menu')
        for word in ('Compress', 'Trash', 'Rename', 'Copy'):
            check('the right-click menu has ' + word, pc.shows(word), pc.words[:500])
        c = pc.where('Compress')
        if c:
            pc.click(*c)
            time.sleep(2)
            shot('compress')
            z = pc.where('zip')
            if z:
                pc.click(*z)
            else:
                pc.key('ret')
            time.sleep(1)
            pc.key('ret')
            made = pc.until('ls %s/Documents/*.zip' % HOME, 10)
            check('Compress makes a zip', made, pc.run('ls %s/Documents' % HOME)[0])
            shot('zipped')
        else:
            pc.key('esc')
    pc.see('pages/list')
    p = pc.where('Budget.txt', left=pc.w * 0.2) or pc.where('Budget', left=pc.w * 0.2)
    if p:
        pc.click(p[0], p[1] - 40)
        pc.key('delete')
        time.sleep(2)
        gone = pc.run('ls %s/Documents %s/.local/share/Trash/files' % (HOME, HOME))[0]
        check('Delete puts it in the Trash', 'Budget' in gone.split('Trash/files')[-1], gone)
        t = pc.where('Trash', right=pc.w * 0.2)
        if check('the Trash is in the list on the left', t is not None):
            pc.click(*t)
            time.sleep(2)
            shot('trash')
            check('and shows it', pc.shows('Budget'), pc.words[:400])
            p = pc.where('Budget', left=pc.w * 0.2)
            if p:
                pc.click(p[0], p[1] - 40, 'right')
                time.sleep(1.5)
                shot('trash-menu')
                r = pc.where('Put back')
                pc.click(*r) if r else pc.key('ret')      # (Put back is the first and the lit one)
                time.sleep(3)
                check('and it does', pc.run('ls %s/Documents/Budget*' % HOME)[1] == 0, pc.run('ls %s/Documents' % HOME)[0])

    # ---- a USB stick
    pc.monitor('drive_add 0 if=none,id=st,format=raw,file=%s' % os.path.abspath(STICK), 0.5)
    said = pc.monitor('device_add usb-storage,id=stick,drive=st,removable=on,bus=x.0,serial=DAYSTICK', 1)
    say('the stick goes in: ' + ' '.join(said.split())[-200:])
    check('a stick that goes in is opened', pc.until('findmnt -rno TARGET,LABEL | grep -q HOLIDAY', 25), pc.run('lsblk; findmnt -r | tail -4')[0])
    where = pc.run("findmnt -rno TARGET,LABEL | awk '$2==\"HOLIDAY\"{print $1}'")[0].strip()
    say('its letter: ' + ' '.join(session('cat ~/.config/hearth/drive-letters.json; lsblk -o NAME,LABEL,UUID,FSTYPE; python3 /usr/share/nimbus/desktop/shell/hearth-files this-pc | grep -o "HOLIDAY[^,]*" | head -3')[0].split()))
    pc.key('esc')
    time.sleep(3)
    shot('stick')
    windows_closed()
    pc.key('meta_l-e')
    time.sleep(6)
    p = pc.find('HOLI', right=pc.w * 0.3, top=pc.h * 0.3)
    if check('it\'s in Files\' list on the left', p is not None, pc.words[:500]):
        pc.click(*p)
        time.sleep(3)
        shot('on-the-stick')
        check('with what\'s on it', pc.shows('Shopping', 'Holiday photo'), pc.words[:400])
        p = pc.where('Shopping', left=pc.w * 0.2)
        if p:
            pc.click(p[0], p[1] - 40)
            pc.key('ctrl-c')
            d = pc.where('Documents', right=pc.w * 0.2)
            if d:
                pc.click(*d)
                time.sleep(2)
                pc.key('ctrl-v')
                check('a file is copied from the stick', there(HOME + '/Documents/Shopping list.txt', 15), pc.run('ls %s/Documents' % HOME)[0])
        # ---- somebody's AppImage, from the stick, opened with a double click
        p = pc.find('HOLI', right=pc.w * 0.155, top=pc.h * 0.3)
        if p:
            pc.click(*p)
            time.sleep(3)
            p = pc.find('DayTest', left=pc.w * 0.2)
            if check('the AppImage is on it', p is not None, pc.words[:300]):
                pc.click(p[0], p[1] - 40)
                pc.key('ret')
                time.sleep(3)
                shot('appimage')
                check('it asks first', pc.shows('Run this app'), pc.words[:400])
                pc.key('right', 'ret')       # (Cancel is the lit one, Run beside it)
                time.sleep(2)
                shot('appimage-said')
                check('the AppImage runs, from a copy (a stick like this can\'t run apps)', there(HOME + '/appimage-ran', 20) and there(HOME + '/Applications/DayTest.AppImage', 2),
                      (pc.words[:300], pc.run('ls -la %s/Applications; findmnt -no OPTIONS /run/media/%s/*' % (HOME, ME))[0]))
                shot('appimage-ran')
    # ---- taken out safely
    time.sleep(8)
    p = pc.find('HOLI', right=pc.w * 0.155, top=pc.h * 0.3)
    if p:
        pc.scroll(p[0], p[1], 3)
        # (the list still moves after the wheel, and it was clicked where the stick had been: Program Files' menu came. Where it is twice.)
        for _ in range(6):
            was, p = p, pc.find('HOLI', right=pc.w * 0.155, top=pc.h * 0.2) or p
            if abs(p[1] - was[1]) < 4:
                break
            time.sleep(1)
        say('the stick is at %d %d in the list' % p)
        pc.click(p[0], p[1], 'right')
        time.sleep(1.5)
        shot('stick-menu')
        # (another row's menu: the list went on under the pointer after all, run 52812898886. Closed, and the stick is looked for again.)
        if not (pc.where('Eject') or pc.where('remove') or pc.where('Unmount')) and pc.shows('Properties'):
            say('another row\'s menu came: closed, and again')
            pc.key('esc')
            time.sleep(3)
            shot('stick-again')
            p = pc.find('HOLI', right=pc.w * 0.155, top=pc.h * 0.2) or p
            pc.click(p[0], p[1], 'right')
            time.sleep(1.5)
            shot('stick-menu')
        e = pc.where('Eject') or pc.where('remove') or pc.where('Unmount') or pc.find('Eject')
        if check('its menu can take it out safely', e is not None, pc.words[:500]):
            pc.click(*e)
            check('and closes it', pc.until('! findmnt -rno LABEL | grep -q HOLIDAY', 20), where)
            time.sleep(2)
            shot('ejected')
            check('and says so', pc.shows('safe', 'can take out', 'remove', 'unplug', 'eject'), pc.words[:500])
    pc.monitor('device_del stick', 1)
    time.sleep(6)
    shot('stick-gone')
    check('pulled out, it isn\'t in the list any more', pc.where('HOLI', right=pc.w * 0.3) is None, pc.words[:400])
    # ---- put in again, and pulled out without a word: gone all the same, and the next time it's opened again
    for n in (1, 2):
        pc.monitor('drive_add 0 if=none,id=st%d,format=raw,file=%s' % (n, os.path.abspath(STICK)), 0.5)
        pc.monitor('device_add usb-storage,id=again%d,drive=st%d,removable=on,bus=x.0,serial=DAYSTICK' % (n, n), 1)
        check('put in again (%d), it opens' % n, pc.until('findmnt -rno TARGET | grep -q /run/media/chris/D', 25), pc.run('lsblk; cat /run/hearth/drives.json; tail -5 /run/log/drives.log')[0])
        time.sleep(3)
        pc.monitor('device_del again%d' % n, 1)
        check('pulled out without Eject, it\'s gone', pc.until('! findmnt -rno TARGET | grep -q /run/media', 15), pc.run('findmnt -r | tail -3; tail -5 /run/log/drives.log')[0])
    # ---- a 7-Zip file, which this PC has no 7-Zip for
    t = session('cd ~/Documents && python3 /usr/share/nimbus/desktop/shell/hearth-files compress 7z ~/Documents/Letters.7z ~/Documents/Letters && bsdtar -tf Letters.7z')[0]
    check('a .7z can be made', 'Letters/one.txt' in t, t)


# ================================================================ work
def work():
    # ---- the network's cable, truthfully
    net = pc.run('nmcli --colors no -t -f DEVICE,TYPE,STATE device; ls /sys/class/net')[0]
    say('network: ' + ' '.join(net.split()))
    shot('cable-in')
    m = pc.monitor('info network', 0.4)
    links = re.findall(r'(\S+): index=0,type=nic', m) or ['virtio-net-pci.0']
    for n in links:
        pc.qmp('set_link', name=n, up=False)
    pc.until('! nmcli --colors no -t -f STATE general | grep -qx connected', 25)
    time.sleep(3)
    pc.key('meta_l-a')
    time.sleep(3)
    shot('cable-out')
    say('nmcli: ' + ' '.join(pc.run('nmcli --colors no -t -f STATE,CONNECTIVITY general; nmcli --colors no -t -f DEVICE,STATE device; cat /sys/class/net/e*/carrier')[0].split()))
    pc.key('esc')
    pc.key('meta_l-i')
    time.sleep(6)
    shot('cable-out-settings')
    check('Settings doesn\'t say it\'s connected with the cable out', not re.search(r'Wired\W{0,4}connected|\bConnected\b', pc.words), pc.words[:500])
    for n in links:
        pc.qmp('set_link', name=n, up=True)
    check('the cable back in, it\'s connected again by itself', pc.until('nmcli --colors no -t -f STATE general | grep -qx connected', 40), pc.run('nmcli --colors no -t device; nmcli --colors no -t connection')[0].replace('\n', ' | '))
    time.sleep(18)      # (Home looks again every 15 seconds)
    shot('cable-back')
    check('and Settings says so', pc.shows('Wired'), pc.words[:500])
    windows_closed()

    # ---- a page written, saved, printed
    pc.run('lpadmin -p Den -E -v ipp://10.0.2.2:8631/ipp/print -m everywhere; lpadmin -d Den', 60)
    say('printers: ' + pc.run('lpstat -p -d')[0])
    by_name('text', 'search-text')
    check('Hearth Text opens from the search', running('hearth-text'), pc.words[:300])
    time.sleep(8)
    pc.type('A letter to print.')
    time.sleep(1)
    shot('text')
    pc.key('ctrl-s')
    time.sleep(4)
    shot('save-as')
    pc.key('ctrl-a')
    pc.type('letter.txt')
    pc.key('ret')
    time.sleep(3)
    found = pc.run('find %s -name "letter*" -not -path "*/.cache/*"' % HOME)[0]
    check('Ctrl+S saves it where it was asked', 'letter' in found, found or pc.words[:300])
    shot('saved')
    pc.key('ctrl-p')
    time.sleep(5)
    shot('print')
    check('Ctrl+P asks how to print', pc.shows('Print'), pc.words[:500])
    d = pc.find('Den', exact=True)
    check('with the printer in its list', d is not None, pc.words[:500])
    if d:
        pc.click(*d)
        time.sleep(1)
    b = pc.where('Print', left=pc.w * 0.6, bottom=pc.h * 0.35, exact=True)
    if b:
        pc.click(*b)
    time.sleep(12)
    shot('printed')
    say('the printer got: ' + ' '.join(os.listdir('day-printed') if os.path.isdir('day-printed') else ['(nothing: no folder)']))
    say('the queue: ' + pc.run('lpstat -W all -o; tail -4 /var/log/cups/error_log')[0])
    check('and the printer gets the page', os.path.isdir('day-printed') and len(os.listdir('day-printed')) > 0, pc.words[:300])
    windows_closed()
    by_name('printers')
    time.sleep(9)
    shot('printers')
    check('Printers shows the one there is', pc.shows('Den'), pc.words[:500])
    windows_closed()

    # ---- screenshots
    pc.key('print')
    if not check('Print Screen saves a picture', pc.until('ls %s/Pictures/Screenshots/*.png' % HOME, 6)):
        say('what it says: ' + session('sh -x $NIMBUS_SHARE/desktop/open.sh screenshot; echo "ended $?"; ls -la ~/Pictures ~/Pictures/Screenshots; ls -ld ~/Pictures')[0][:1500].replace('\n', ' | '))
    shot('screenshot-said')
    check('and says so', pc.shows('Screenshot'), pc.words[:300])
    pc.key('meta_l-shift-s')
    time.sleep(2.5)
    shot('area')
    pc.drag(300, 250, 700, 500)
    time.sleep(2)
    shot('area-picked')
    k = pc.where('Take', top=pc.h * 0.3, exact=True)
    n = pc.run('ls -R %s/Pictures | grep -c png' % HOME)[0]
    if k:
        pc.click(*k)
    else:
        pc.key('ret')
    time.sleep(4)
    shot('area-taken')
    pc.key('esc', 'esc')
    windows_closed()

    # ---- the web
    by_name('browser')
    check('Hearth Browser opens', running('firefox', 25), pc.words[:300])
    time.sleep(15)
    shot('browser')
    pc.key('ctrl-l')
    pc.type('example.com')
    pc.key('ret')
    time.sleep(8)
    shot('web')
    check('a page from the web shows', pc.shows('Example Domain', 'documentation examples', 'illustrative'), pc.words[:400])
    windows_closed()

    # ---- an app from the Hearth Store, a Flatpak
    by_name('store')
    check('the Hearth Store opens', running('hearth-store-app'), pc.words[:300])
    time.sleep(15)
    shot('store')
    say('Flathub: ' + session('curl -sS -m 15 -o /dev/null -w "%{http_code} %{time_total}" https://flathub.org/api/v2/stats; cat /etc/resolv.conf')[0].replace('\n', ' | '))
    pc.key('ctrl-f')
    time.sleep(1)
    pc.type('openttd')
    pc.key('ret')
    time.sleep(12)
    shot('store-found')
    p = pc.where('OpenTTD', top=pc.h * 0.2)
    if check('the Store finds an app on Flathub', p is not None, pc.words[:500]):
        pc.click(*p)
        time.sleep(6)
        shot('store-app')
        g = pc.where('Get the')
        if not g:       # (white on light blue is hard to read: it's under this line)
            c = pc.find('closest match')
            g = c and (c[0] - 28, c[1] + 26)
        if check('it can be had', g is not None, pc.words[:500]):
            pc.click(*g)
            time.sleep(6)
            shot('store-getting')
            # the app's own page: Get, beside who it's for
            # (white on light blue can't be read: it's over the line that says how much there is to download)
            b = pc.find('MB to download', left=pc.w * 0.6, top=pc.h * 0.2, bottom=pc.h * 0.45)
            b = b and (pc.w * 0.727, b[1] - 40)
            if check('its page has Get', b is not None, pc.words[:500]):
                pc.click(*b)
                time.sleep(8)
                shot('store-asked')
            got = False
            for _ in range(12 if b else 0):
                got = pc.until(session_word('flatpak list --app --columns=application | grep -qi openttd'), 60, 10)
                if got:
                    break
                pc.scroll(pc.w * 0.4, pc.h * 0.7, 1)     # (somebody's there: the screen goes off after ten minutes without anybody)
            shot('store-got')
            if check('it\'s installed', got, session('flatpak list; ps aux | grep -i flatpak | cut -c1-150 | head -5')[0]):
                time.sleep(4)
                windows_closed()
                by_name('openttd', 'store-app-in-menu')
                check('it opens from the app menu', running('openttd', 40), pc.words[:300])
                time.sleep(10)
                shot('store-app-open')


def session_word(cmd):
    """The same as session(), as a line for pc.until."""
    return "su -s /bin/sh -c 'export HOME=%s XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; %s' %s" % (HOME, cmd.replace("'", "'\\''"), ME)


# ================================================================ looks
def looks():
    session('gsettings get org.gnome.desktop.interface gtk-theme')
    say('GTK: ' + ' '.join(session('gsettings get org.gnome.desktop.interface gtk-theme; gsettings get org.gnome.desktop.interface color-scheme; cat ~/.config/gtk-3.0/settings.ini')[0].split()))

    def tour(tag):
        for word, name, program in (('files', 'files', ''), ('settings', 'settings', 'hearth-settings-app'), ('text', 'text', 'hearth-text'), ('store', 'store', 'hearth-store-app')):
            if name == 'files':
                pc.key('meta_l-e')
            else:
                by_name(word)
            time.sleep(8 if name != 'store' else 12)
            shot('%s-%s' % (tag, name))
            windows_closed()
        pc.key('meta_l')
        time.sleep(2)
        shot(tag + '-menu')
        pc.key('esc', 'esc')
        time.sleep(1)

    def bright():
        """How light the last picture is, 0 to 255."""
        import subprocess
        t = subprocess.run('pngtopnm %s.png | ppmtopgm | pamsumm -mean -brief' % pc.last, shell=True, capture_output=True, text=True).stdout
        return float(t.strip() or 0)

    pc.key('meta_l-e')
    time.sleep(6)
    shot('dark')
    dark = bright()
    windows_closed()
    session('quickshell ipc -p /usr/share/nimbus/desktop/shell call settings page appearance')
    time.sleep(5)
    p = pc.scroll_to('Mode', pc.w * 0.6, pc.h * 0.6)
    b = pc.where('Light', left=pc.w * 0.6)
    if check('Light is there to pick', b is not None, pc.words[:400]):
        pc.click(*b)
        time.sleep(5)
        shot('light-settings')
        check('a click on Light makes it light', pc.run('grep -c \'"mode": *"light"\' %s/.local/share/nimbus/desktop.json' % HOME)[0].strip() == '1', pc.run('cat %s/.local/share/nimbus/desktop.json' % HOME)[0][:300])
        windows_closed()
        tour('light')
        check('the desktop really is lighter', bright() > dark + 40, (dark, bright()))
        t = session('gsettings get org.gnome.desktop.interface gtk-theme; gsettings get org.gnome.desktop.interface color-scheme')[0]
        check('other people\'s programs are told', 'dark' not in t, t)
        opened('gcr-viewer /etc/ssl/cert.pem') if pc.run('command -v gcr-viewer')[1] == 0 else opened('/usr/lib/hearth-browser/firefox/firefox', 'about:support')
        time.sleep(15)
        shot('light-other')
        windows_closed()
        session('quickshell ipc -p /usr/share/nimbus/desktop/shell call settings set mode dark')
        time.sleep(3)

    # ---- 100 to 200 percent, picked in Settings › Display
    for percent in (125, 150, 200):
        session('quickshell ipc -p /usr/share/nimbus/desktop/shell call settings page display')
        time.sleep(6)
        p = None
        for _ in range(8):
            pc.see('pages/list')
            p = pc.where('Change the size of', left=pc.w * 0.3, bottom=pc.h * 0.72)      # (what's under "Scale")
            if p:
                break
            pc.scroll(pc.w * 0.6, pc.h * 0.6, 3)
        if not check('Scale is in Display (for %d %%)' % percent, p is not None, pc.words[:400]):
            break
        pc.click(pc.w * 0.86, p[1] - 6)
        time.sleep(2)
        shot('scale-%d-list' % percent)
        o = pc.where('%d%%' % percent) or pc.where('%d %%' % percent) or pc.where(str(percent))
        if not o:       # (further down the list, on a screen this full)
            pc.scroll(pc.w * 0.7, pc.h * 0.6, 3)
            o = pc.find('%d%%' % percent, left=pc.w * 0.35)      # (the list's words start 0.39 across)
        if not check('%d %% is there to pick' % percent, o is not None, pc.words[:500]):
            pc.key('esc')
            break
        pc.click(*o)
        # The mouse off the dock (what it says about the icon under it is over the words at the bottom), then one picture, read
        # once, and pressed: reading takes seconds here, and the question lasts 15. What it said is checked after.
        pc.point(pc.w * 0.5, pc.h * 0.12)
        time.sleep(4)
        shot('scale-%d-asked' % percent)
        k = pc.read('Keep these settings', 'cat', 0, 0, 9999, 9999, False)      # (not the question's own "Keep these display settings?")
        if k:
            pc.click(*k)
        else:
            pc.key('x')     # (the bottom says so: X Keep these settings)
        say('kept with ' + ('the mouse' if k else 'X'))
        check('it asks to keep it', (k or pc.where('Keep these display') or pc.where('Going back to')) is not None, pc.words[:300])
        time.sleep(26)      # (longer than an unkept one lasts)
        t = session('wlr-randr | grep -i scale')[0]
        check('the screen stays at %d %%' % percent, ('%.2f' % (percent / 100)) in t, t)
        shot('scale-%d-kept' % percent)
        windows_closed()
        tour('scale-%d' % percent)
        pc.key('meta_l-a')
        time.sleep(3)
        shot('scale-%d-quick' % percent)
        pc.key('esc')
    pc.run('sync')


# ================================================================ people
def people():
    locked = 'quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state'

    def is_locked(yes, limit=15):
        end = time.time() + limit
        while time.time() < end:
            if ('"locked":%s' % ('true' if yes else 'false')) in session(locked)[0].replace(' ', ''):
                return True
            time.sleep(1)
        return False

    # ---- a slip, and the right one typed straight after it, faster than the PC says no
    for how, first in (('a slip', PASSWORD[:4] + 'qq'), ('an Enter with nothing typed', '')):
        pc.key('meta_l-l')
        check('Win+L locks (%s)' % how, is_locked(True))
        time.sleep(2.5)
        pc.type(first)
        pc.key('ret')
        pc.type(PASSWORD)
        pc.key('ret')
        if not check('%s, then the right password straight after: it opens' % how, is_locked(False, 20)):
            shot('not-unlocked')
            pc.type(PASSWORD)
            pc.key('ret')
            is_locked(False, 20)
        time.sleep(1.5)
    pc.key('meta_l-l')
    is_locked(True)
    time.sleep(2)
    pc.type('wrong')
    pc.key('ret')
    time.sleep(5)
    shot('wrong')
    check('a wrong one is still wrong, and said', is_locked(True, 3) and pc.shows("isn't right", 'isn’t right', 'right'), pc.words[:300])
    pc.hold('shift', True)
    pc.hold('shift', False)
    pc.key('caps_lock')
    pc.type('ab')
    time.sleep(1)
    shot('caps')
    check('Caps Lock is said', pc.shows('Caps Lock'), pc.words[:300])
    pc.key('caps_lock', 'esc')
    pc.type(PASSWORD)
    pc.key('ret')
    check('and the right one opens it', is_locked(False, 20))

    # ---- the screen dark, woken by a letter, then the password
    pc.key('meta_l-l')
    is_locked(True)
    time.sleep(1)

    pc.type(PASSWORD)
    pc.key('ret')
    is_locked(False, 20)

    # ---- a second person, made in Settings
    session('quickshell ipc -p /usr/share/nimbus/desktop/shell call settings page users')
    time.sleep(6)
    shot('people')
    p = None
    for _ in range(8):
        pc.see('pages/list')
        p = pc.where('Account name', left=pc.w * 0.3, bottom=pc.h * 0.6)
        if p:
            break
        pc.scroll(pc.w * 0.6, pc.h * 0.6, 3)
    if check('Settings can add somebody', p is not None, pc.words[:500]):
        # (each box is below the one before)
        for words, text in (('Account name', 'dana'), ('Full name', 'Dana Test'), ('Password (at', 'dana pass 1'), ('Password again', 'dana pass 1')):
            b = pc.find(words, left=pc.w * 0.3)
            if check('its box "%s" is there' % words, b is not None, pc.words[:400]):
                pc.click(*b)
                pc.type(text)
                time.sleep(0.5)
        shot('add-person')
        b = pc.find('Add account', left=pc.w * 0.3)
        if b:
            pc.click(*b)
        else:
            pc.key('ret')
        time.sleep(5)
        shot('add-person-asked')
        if pc.shows('Authentic', 'administrator', 'password'):
            pc.type(PASSWORD)
            pc.key('ret')
            time.sleep(5)
        shot('people-now')
        made = pc.run('getent passwd | grep -i "Dana"')[0]
        if check('the second person has an account', 'dana' in made.lower(), made or pc.words[:500]):
            name = made.split(':')[0]
            uid = int(made.split(':')[2])
            g = pc.run('id -Gn ' + name)[0].split()
            check('with what a person needs: graphics, sound, their folders', {'video', 'render', 'audio'} <= set(g) and pc.run('ls -d /home/%s/Pictures /home/%s/AppData' % (name, name))[1] == 0, (g, pc.run('ls -la /home/' + name)[0]))
            check('and isn\'t an administrator', 'wheel' not in pc.run('id -Gn ' + name)[0])
            check('nobody else can look in their folders, nor they in yours', pc.run("su -s /bin/sh -c 'ls %s/Documents' %s" % (HOME, name))[1] != 0, pc.run('ls -ld /home/*')[0])
            windows_closed()
            session('quickshell ipc -p /usr/share/nimbus/desktop/shell call leave logout')
            time.sleep(2)
            pc.key('ret')
            if check('Log out ends at the login screen', pc.until('[ ! -e /run/user/1000/hearth-shell-up ] && ls /run/user/*/hearth-greeter-ready', 60)):
                time.sleep(5)
                shot('login-two')
                check('both are on the login screen', pc.shows('Chris') and pc.shows('Dana'), pc.words[:300])
                p = pc.where('Dana')
                if p:
                    pc.click(p[0], p[1] - 40)
                    time.sleep(2)
                    pc.type('dana pass 1')
                    pc.key('ret')
                    if check('the second person signs in', pc.until('[ -e /run/user/%d/hearth-shell-up ]' % uid, 120), pc.run('tail -5 /run/log/greeter.log')[0]):
                        time.sleep(12)
                        shot('second-desktop')


# ================================================================ sleep (on its own: a virtual card forgets its pictures while asleep)
def sleep():
    locked = 'quickshell ipc -p /usr/share/nimbus/desktop/shell call lock state'

    def is_locked(yes, limit=15):
        end = time.time() + limit
        while time.time() < end:
            if ('"locked":%s' % ('true' if yes else 'false')) in session(locked)[0].replace(' ', ''):
                return True
            time.sleep(1)
        return False

    say('sleep: ' + ' '.join(pc.run('cat /sys/power/state /sys/power/mem_sleep; loginctl show -p CanSuspend 2>/dev/null; busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanSuspend')[0].split()))
    pc.key('ctrl-alt-delete')
    time.sleep(3)
    shot('power')
    p = pc.where('Sleep')
    if p:
        pc.click(*p)
    else:       # (the picture's words aren't always read: Shut down is the one that's lit, Sleep two above it)
        pc.key('up', 'up', 'ret')
    slept = False
    end = time.time() + 30
    while time.time() < end and not slept:
        slept = pc.qmp('query-status').get('return', {}).get('status') == 'suspended'
        time.sleep(1)
    if check('a click on it puts the PC to sleep', slept):
        time.sleep(5)
        pc.qmp('system_wakeup')
    time.sleep(8)
    ok = pc.until('true', 20)
    check('and it wakes', ok)
    shot('woken')
    say('after sleep: ' + pc.run('dmesg | grep -iE "PM:|suspend|virtio" | tail -12; tail -5 /run/log/logind.log')[0])
    if is_locked(True, 3):
        pc.type(PASSWORD)
        pc.key('ret')
        check('the password opens it after sleep', is_locked(False, 20))
    time.sleep(2)
    shot('after-sleep')


# ================================================================ the start of the day
def begin(slowly=False):
    """The first start's page filled in, to a desktop with nothing on it. slowly: a picture of each step."""
    if not check('it starts', pc.listen()) or not check('the first start\'s page', pc.until('ls /run/user/*/hearth-greeter-ready', 150)):
        print(open('console-day-%s.log' % PART, errors='replace').read()[-5000:])
        finish()
    time.sleep(4)
    step = (lambda name: (time.sleep(1), shot('signup-' + name))) if slowly else (lambda name: None)
    step('page')
    pc.type('Chris Test')
    step('name')
    pc.key('ret', 'ret')
    step('next')
    pc.type(PASSWORD)
    pc.key('ret')
    pc.type(PASSWORD)
    step('password')
    pc.key('ret')
    if slowly:
        time.sleep(1.5)
        shot('signup-going')
    if not check('the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
        shot('nothing')
        finish()
    time.sleep(10)
    shot('desktop')
    pc.take_mouse()
    pc.point(pc.w / 2, pc.h / 2)
    pc.first_question()
    answered()
    windows_closed()


def go(parts):
    begin()
    try:
        parts[PART]()
    except Exception as e:      # (what was found so far is still said)
        import traceback
        traceback.print_exc()
        check('the test itself', False, repr(e))
    finish()


def stores():
    import store_day
    store_day.run(sys.modules['__main__'])


def words():
    import words_day
    words_day.run(sys.modules['__main__'])


if __name__ == '__main__':
    go({'words': words, 'files': files, 'work': work, 'looks': looks, 'people': people, 'sleep': sleep, **{p: stores for p in ('store', 'store-open', 'store-claude', 'store-parts', 'store-bad', 'store-server', 'store-home', 'store-home-apps', 'store-home-more', 'store-home-ai')}})
