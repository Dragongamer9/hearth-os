"""The Hearth Store on an ordinary PC (day.py's parts "store", "store-parts" and "store-bad"): real items from the live list are got,
opened, updated and removed in the started system, over the real internet, the way a person does it or through the same commands
the Store runs. What each part covers is in apps/STORE.md.

store        by mouse: a program for the whole PC (Tailscale) with the administrator's password, an app of Hearth's, AppImages, one that
             can't work here; a .deb and an .rpm opened from Files; then Syncthing, Ludusavi, restic, rclone and Hearth AI, used, and a restart
store-server Podman as an ordinary person, and one of Home server's apps (Vaultwarden) got, answering and off again
store-parts  every one of Hearth's apps in the live list: got and opened; Update all; the version before, and removed with its files kept
store-claude Claude Desktop from Anthropic, its sign-in page, its sandbox, its link, its daily update, Claude Code, Hearth Helper; removed
store-bad    a program that stops the PC dead whenever it's used: the PC starts, and leaves it off by the third start; taken away,
             everything else as it was, across restarts and with another system under it"""
import base64
import io
import json
import os
import subprocess
import tarfile
import time
import urllib.request

APPS = '/home/chris/.local/share/hearth/parts'
CATALOG = json.load(open('live-catalog.json')) if os.path.exists('live-catalog.json') else {'apps': []}


class Day:
    """day.py's own things, by their names there."""

    def __init__(self, day):
        self.__dict__['day'] = day

    def __getattr__(self, n):
        return getattr(self.day, n)


def lines(t):
    return [x for x in t.replace('\r', '').split('\n') if x.strip()]


def root(d, cmd, limit=60):
    return d.pc.run(cmd, limit)


def admin(d, *words, limit=600):
    """What the Store asks of hearth-admin, after the password, with its newest signed list on stdin (as it does)."""
    root(d, '''cd /tmp && { [ -s list.in ] || python3 -c 'import json, subprocess as s
g = lambda u: s.run(["curl", "-fsS", "--retry", "3", u], capture_output=True, check=True).stdout.decode()
u = "https://hearthos.fun/store/catalog.json"
open("list.in", "w").write(json.dumps({"catalog": g(u), "sig": g(u + ".sig").strip()}))'; }''', 60)
    return d.pc.run('( set -o pipefail; PKEXEC_UID=1000 timeout %d /usr/libexec/nimbus/hearth-admin %s </tmp/list.in 2>&1 | tail -4 )' % (limit, ' '.join(words)), limit + 20)


def page(d, app, name):
    d.opened('hearth-store-app', '--app', app)
    if not d.check('the Store opens on %s' % app, d.running('hearth-store-app --app %s' % app, 20)):
        return False
    time.sleep(9)
    d.shot(name)
    return True


def main_button(d, then):
    """The big button on an app's page: right over "Check for updates" (white on blue can't be read off a picture). `then`: what is so
    once it was pressed; a click on a busy PC is sometimes lost, so it's pressed up to three times, as anybody would."""
    p = d.pc.find('Check for updates', right=d.pc.w * 0.45)
    if not d.check('its page has its buttons', p is not None, d.pc.words[:400]):
        return False
    for _ in range(3):
        d.pc.click(p[0], p[1] - 50)
        if d.pc.until(then, 15, 1):
            return True
    return d.check('its button does something', False, d.pc.words[:200] + d.session('cat ~/.cache/hearth/store/releases.json | head -c 500; for u in https://api.github.com/rate_limit https://github.com/Hearth-Organization/hearth-ai-command-center/releases/latest; do curl -sS -m 20 -o /dev/null -w "%{http_code} %{redirect_url} " $u; done', 60)[0])


def extra_version(d, i):
    try:
        return json.loads(root(d, 'hearth-extra status')[0].strip().split('\n')[-1]).get(i, {}).get('version', '')
    except (ValueError, IndexError):
        return ''


# ================================================================ store
def store(d):
    pc = d.pc
    t = root(d, '/usr/libexec/nimbus/hearth-diskguard status')[0]
    d.check('the drive with your files is the one that\'s watched', '"size": 4' in t, t)     # (the test's own is 40 GB)
    # ---- Tailscale, by mouse, with the administrator's password
    d.check('Tailscale isn\'t here before', root(d, 'command -v tailscale || echo none')[0].strip().endswith('none'))
    if page(d, 'tailscale', 'tailscale') and main_button(d, 'pgrep -x pkexec'):
        time.sleep(4)
        d.shot('tailscale-password')
        pc.type(d.PASSWORD)
        pc.key('ret')
        d.check('Tailscale is put in', pc.until('[ -x /usr/bin/tailscale ]', 240, 3), root(d, 'hearth-extra status; tail -5 /run/log/extras.log')[0])
        time.sleep(5)
        d.shot('tailscale-got')
        t = d.session('tailscale version | head -1')[0]
        d.check('and answers', extra_version(d, 'tailscale') and extra_version(d, 'tailscale') in t, t)
        d.windows_closed()
    # what Settings' switch runs
    # (started in their session, as Settings is: only somebody at the PC may)
    d.opened('sh', '-c', '"exec pkexec /usr/libexec/nimbus/hearth-home-server-helper tailscale start > /tmp/ts.log 2>&1"')
    d.check('Settings can start it, without a password', pc.until('grep -q \'"ok": true\' /tmp/ts.log', 60, 2), root(d, 'cat /tmp/ts.log')[0])
    d.check('and it waits to be signed in to', pc.until('tailscale status 2>&1 | grep -qiE "logged out|needs login|NeedsLogin"', 40, 2), root(d, 'tailscale status; tail -15 /run/log/tailscaled.log')[0])
    d.opened('hearth-settings-app', '--page', 'hs-tailscale')
    time.sleep(8)
    d.shot('tailscale-settings')
    d.check('Settings sees it', not pc.shows("isn't on this PC"), pc.words[:300])
    d.windows_closed()

    # ---- one that can't work here says so, and what to use instead
    if page(d, 'beacon', 'cant'):
        d.check('it says why, before anything is pressed', pc.shows('Debian package') and pc.shows('Not here'), pc.words[:500])
        d.windows_closed()

    # ---- an AppImage from the live list
    e = 'capture-card'
    f = d.HOME + '/.local/share/hearth/store/apps/' + e
    if page(d, e, 'appimage') and main_button(d, 'ls -A %s | grep -q .' % f):
        d.check('an AppImage is got', pc.until('ls %s/*.AppImage' % f, 300, 4), root(d, 'ls -la %s' % f)[0])
        time.sleep(6)
        d.shot('appimage-got')
        d.windows_closed()
        d.opened('sh', '-c', '"exec %s/*.AppImage"' % f)
        d.check('and opens', d.running('capture-card', 30), root(d, 'ps -u chris -o args= | tail -8')[0])
        time.sleep(5)
        d.shot('appimage-open')
        d.windows_closed()
    electron(d)

    # ---- a .deb and an .rpm, opened the way Files does
    root(d, 'printf "!<arch>\\n" > /home/chris/Downloads/google-chrome-stable.deb; printf "\\355\\253\\356\\333" > /home/chris/Downloads/thing.rpm; chown chris: /home/chris/Downloads/*')
    for f, words in (('google-chrome-stable.deb', 'Flatpak'), ('thing.rpm', 'Fedora')):
        d.session('hearth-install-package ~/Downloads/%s' % f)
        time.sleep(4)
        d.shot('package-' + f.rsplit('.', 1)[1])
        d.check('%s says what it is and what to use' % f, pc.shows("can't be installed") and pc.shows(words), pc.words[:500])
        d.windows_closed()

    others(d)


def electron(d):
    """The AI Command Center: Electron, which asks the system for NSS."""
    pc = d.pc
    f = d.HOME + '/.local/share/hearth/store/apps/command-center'
    if not page(d, 'command-center', 'command-center') or not main_button(d, 'ls -A %s | grep -q .' % f):
        return
    if d.check('the AI Command Center is got', pc.until('ls %s/*.AppImage' % f, 400, 5), root(d, 'ls -la %s' % f)[0]):
        time.sleep(8)
        # the page that says it's done has Open lit: Enter presses it, as a controller's A does
        run = 'pgrep -u chris -f mount_.*type=renderer'
        d.pc.key('ret')
        d.check('its Open opens it', pc.until(run, 60, 2), root(d, 'ps -u chris -o args= | tail -8')[0])
        d.check('through Xwayland, as the list for this Hearth says', '--ozone-platform=x11' in root(d, 'pgrep -a -u chris -f mount_; grep Exec= %s/.local/share/applications/*ommand-center*.desktop' % d.HOME)[0])
        own = ('New chat', 'Reverse Eng', 'Habitat', 'Agent Desktop')      # (words of its own: the Store's page behind it names it too)
        seen = False
        for _ in range(8):
            time.sleep(6)
            pc.see('pages/cc')
            seen = pc.shows(*own)
            if seen or pc.shows('failed to start'):
                break
        d.shot('command-center-open')
        if not seen:      # what it says itself, and which way of opening it shows its window
            d.say('the PC then: ' + root(d, 'free -m | sed -n 2p; df -h /tmp /dev/shm /home | tail -3; ls -la /home/chris/.config | tail -5')[0].replace('\n', ' / '))
            root(d, 'cd /tmp && rm -rf squashfs-root && %s/*.AppImage --appimage-extract >/dev/null 2>&1; sed "s/show: false,/show: true ,/g" -i squashfs-root/resources/app.asar; chmod -R a+rX squashfs-root' % f, 200)
            for n, w in (('again', f + '/*.AppImage'), ('x11', f + '/*.AppImage --ozone-platform=x11'), ('shown-at-once', '/tmp/squashfs-root/AppRun')):
                root(d, 'pkill -u chris -f mount_; pkill -u chris -f squashfs-root; sleep 4')
                d.opened('sh', '-c', '"ELECTRON_ENABLE_LOGGING=1 exec %s > /tmp/cc-%s.log 2>&1"' % (w, n))
                time.sleep(30)
                d.shot('command-center-' + n)
                d.say('%s: its window shows: %s | %s' % (n, pc.shows(*own), root(d, 'grep -vE "GetVSync|dbus/|Content Security" /tmp/cc-%s.log | cut -c1-300 | tail -c 700' % n)[0].replace('\n', ' ')))
            root(d, 'pkill -u chris -f squashfs-root')
        d.check('with its window', seen, pc.words[:300])
        root(d, 'pkill -u chris -f mount_')


def store_open(d):
    """An app opened from the Store right after Get, and the Store closed at once ("failed to start", twice, Dec 25). First what does it:
    whatever started the app ends, and what's left in its group is ended with it. Then the Store itself."""
    pc = d.pc
    f = d.HOME + '/.local/share/hearth/store/apps/command-center'
    if not page(d, 'command-center', 'command-center') or not main_button(d, 'ls -A %s | grep -q .' % f):
        return
    if not d.check('the AI Command Center is got', pc.until('ls %s/*.AppImage' % f, 400, 5), root(d, 'ls -la %s' % f)[0]):
        return
    time.sleep(8)
    started = 'pgrep -u chris -f mount_'
    store = '-u chris -x hearth-store-ap'       # (the kernel keeps 15 letters of a name: the whole one never matched, so the Store was never looked for)
    own = ('New chat', 'Reverse Eng', 'Habitat', 'Agent Desktop')

    def shown(name):
        for _ in range(8):
            time.sleep(6)
            pc.see('pages/cc')
            if pc.shows(*own) or pc.shows('failed to start'):
                break
        d.shot(name)
        good = pc.shows(*own) and not pc.shows('failed to start')
        said = pc.words[:300]
        root(d, 'pkill -u chris -f mount_; sleep 5')
        return good, said
    # what did it, and what it takes: the same app from a service that ends as soon as its page is being made
    for name, first in (('same-group', ''), ('own-group', 'setsid ')):
        words = '#!/bin/sh\n%s%s/*.AppImage --ozone-platform=x11 >/tmp/cc-%s.log 2>&1 &\nuntil pgrep -f mount_.*type=renderer >/dev/null; do sleep 0.1; done\n' % (first, f, name)
        root(d, 'echo %s | base64 -d > /tmp/open-%s; chmod 755 /tmp/open-%s; rm -f /tmp/cc-%s.log' % (base64.b64encode(words.encode()).decode(), name, name, name))
        d.session('systemd-run --user --quiet /tmp/open-' + name, 20)
        good, said = shown('opened-by-one-that-ends-' + name)
        d.say('opened by something that ends at once, %s: %s | %s' % (name, 'its window is there' if good else 'NO window', said[:160]))
        if name == 'own-group':
            d.check('in its own group an app outlives what opened it', good, said + root(d, 'tail -5 /tmp/cc-%s.log' % name)[0])
    # the Store: Open, and closed the moment the app is on its way
    for how, end in (('closed', None), ('ended', 'pkill ' + store)):
        root(d, 'pkill %s; sleep 2' % store)
        if not page(d, 'command-center', 'command-center-' + how) or not d.check('the Store runs', root(d, 'pgrep ' + store)[1] == 0) or not main_button(d, started):
            return
        # (at once, while the Store's window is still the one with the keys: a moment later Alt+F4 closes the app)
        if end:
            root(d, end)
        else:
            pc.key('alt-f4')      # as anybody would
        d.check('the Store is %s' % how, pc.until('! pgrep ' + store, 8, 1))
        good, said = shown('store-' + how)
        d.check('the Store %s right after Open: the app is there' % how, good, said)


def others(d):
    pc = d.pc
    for i in ('syncthing', 'ludusavi', 'restic', 'rclone', 'hearth-ai'):
        t, c = admin(d, 'system-part-install', i)
        d.check('%s is put in' % i, c == 0 and extra_version(d, i), t)
    # ---- Debian's Home server helper would be a step back here: left alone, the built-in one goes on
    t, c = admin(d, 'system-part-install', 'hearth-home-server-helper')
    d.check("a helper that doesn't know this Hearth isn't put over the one that does", c != 0 and 'nothing changed' in t and root(d, 'ls /var/lib/hearth/system-parts/hearth-home-server-helper/*/hearth-home-server-helper 2>/dev/null | wc -l')[0].strip() == '0', t)
    # ---- Syncthing, turned on as Settings does
    d.session('systemctl --user enable --now syncthing.service', 40)
    d.check('Syncthing runs and answers', pc.until('curl -sS -m 3 http://127.0.0.1:8384/rest/noauth/health | grep -q OK', 60, 2), d.session('systemctl --user status syncthing; tail -8 ~/.local/state/hearth/log/syncthing.log')[0][-700:])
    # ---- the games' saves page's helper, a backup and back
    t, c = d.session('python3 /usr/share/nimbus/desktop/shell/hearth-saves status | head -c 300', 240)
    d.check('Saved games finds Ludusavi', '"ludusavi": true' in t, t)
    t, c = d.session('export RESTIC_PASSWORD=x; cd ~; mkdir -p Papers; echo mine > Papers/a; restic init -q -r b; restic backup -q -r b Papers; restic restore -q -r b latest --target back; cat back/*/chris/Papers/a back/Papers/a 2>/dev/null', 90)
    d.check('restic backs up and brings back', 'mine' in t, t[-400:])
    t, c = d.session('rclone version | head -1; rclone copy ~/Papers ~/copied && cat ~/copied/a')
    d.check('rclone copies', 'mine' in t, t)
    # ---- Hearth AI, got from the maker's .deb without dpkg: in the menu, and it opens
    d.check('Hearth AI is in the app menu', root(d, 'cat /usr/local/share/applications/hearth-ai.desktop | grep -c Exec=')[0].strip() == '1')
    d.opened('sh', '-c', '"exec hearth-ai > /tmp/ai.log 2>&1"')
    d.check('and opens', d.running('hearth-ai.*type=renderer', 60), root(d, 'tail -15 /tmp/ai.log')[0])
    time.sleep(12)
    d.shot('hearth-ai-open')
    root(d, 'pkill -u chris -f hearth-ai')
    # ---- taken away: nothing of it is left, what the person made is
    for i, gone in (('hearth-ai', '/usr/local/share/applications/hearth-ai.desktop'),):
        t, c = admin(d, 'system-part-remove', i)
        d.check('%s comes off completely' % i, c == 0 and root(d, 'ls -d %s /data/system/extras/%s /run/hearth/extras/at/%s 2>/dev/null | wc -l' % (gone, i, i))[0].strip() == '0', t)
    d.check('what the person made is still there', d.session('cat ~/Papers/a')[0].strip() == 'mine')
    before = root(d, 'cat /data/system/extras/state.json')[0]
    # ---- a restart: Tailscale (turned on) and Syncthing are there again, by themselves
    d.check('Tailscale was turned on for good', root(d, 'systemctl enable tailscaled.service; systemctl is-enabled tailscaled.service')[0].strip().endswith('enabled'))
    again(d)
    d.check('after a restart it\'s all still there', d.pc.until('[ -x /usr/bin/tailscale ] && [ -x /usr/bin/syncthing ] && systemctl is-active --quiet tailscaled', 60, 2), root(d, 'cat /run/log/extras.log; hearth-extra status; systemctl status tailscaled; ls -la /run/hearth/extras/bin')[0])
    d.check('and nothing else changed', json.loads(before).keys() == json.loads(root(d, 'cat /data/system/extras/state.json')[0]).keys())


def store_server(d):
    pc = d.pc
    t, c = admin(d, 'system-part-install', 'podman')
    d.check('podman is put in', c == 0 and extra_version(d, 'podman'), t)
    # ---- Podman: as the person, a container that runs, one of Home server's apps answering, and gone again
    t, c = d.session('podman run --rm quay.io/podman/hello', 240)
    d.check('a container runs as the person', c == 0 and 'Hello Podman World' in t, t[-900:])
    d.check('and Podman is nobody\'s root', d.session('podman info -f "{{.Host.Security.Rootless}} {{.Store.GraphDriverName}} {{.Host.NetworkBackend}}"')[0].strip().startswith('true'), t[-300:])
    t, c = d.session('python3 /usr/share/nimbus/desktop/shell/hearth-oss-server install vaultwarden', 500)
    d.check('Home server\'s Vaultwarden is got', c == 0, t[-700:])
    t, c = d.session('python3 /usr/share/nimbus/desktop/shell/hearth-oss-server on vaultwarden', 90)
    port = root(d, "sed -n \"s/.*'vaultwarden'.*'port': \\([0-9]*\\).*/\\1/p\" /usr/share/nimbus/desktop/shell/hearth-oss-server | head -1")[0].strip() or '8222'
    up = pc.until('curl -fsS -m 3 -o /dev/null http://127.0.0.1:%s/alive' % port, 90, 3)
    d.check('and answers on its port (%s)' % port, up, t[-300:] + d.session('systemctl --user status hearth-vaultwarden; tail -12 ~/.local/state/hearth/log/hearth-vaultwarden.log; podman ps -a')[0][-900:])
    d.session('python3 /usr/share/nimbus/desktop/shell/hearth-oss-server off vaultwarden', 90)
    t, c = admin(d, 'system-part-remove', 'podman')
    d.check('Podman comes off completely, the app\'s data stays', c == 0 and root(d, 'ls -d /usr/bin/podman /data/system/extras/podman 2>/dev/null | grep -c extras; [ -e /usr/bin/podman ] && echo there')[0].strip() == '0' and d.session('ls -d ~/.local/share/hearth/containers ~/.local/share/hearth/vaultwarden')[1] == 0, t)


def again(d, off=True, extra=None):
    """The PC is turned off and on again (off: in the ordinary way), with `extra` laid over its start-up system."""
    if off:
        d.pc.run('sync; (sleep 1; poweroff) >/dev/null 2>&1 &', 10)
    for _ in range(90):
        if d.pc.p.poll() is not None:
            break
        time.sleep(1)
    else:
        d.check('the PC turns off', False)
        d.pc.p.kill()
        d.pc.p.wait()
    d.day.pc = d.day.start('day-%s-%d' % (d.PART, time.time()), extra)
    d.day.pc.lost = d.day.finish
    up = d.day.pc.listen() and d.day.pc.until('[ -e /run/hearth/started-ok ]', 150)
    d.check('it starts again', up)
    return up


# ================================================================ store-parts
def store_parts(d):
    pc = d.pc
    live = {e['part']['id']: e for e in CATALOG['apps'] if e.get('part') and not e['part'].get('system')}
    also = json.loads(root(d, 'cat /usr/share/hearth/store/also-for.json')[0])
    skip = set(also['notHere']) | {'mantel', 'hearth-session', 'hearth-link', 'hearth-layout', 'hearth-game-mode', 'hearth-file-chooser', 'hearth-pad-host', 'hearth-boot-checks'}
    todo = [i for i in live if i not in skip and live[i]['id'] not in also['notHere'] and live[i].get('open') and i not in also['mustHave']]
    d.say('%d apps in the live list to get and open' % len(todo))
    got, opens = [], []
    for i in todo:
        p = live[i]['part']
        t, c = d.session('hearth-part install %s %s "%s" %s %s %s' % (i, p['version'], p['url'], p['sha256'], p['os'], p['path']), 240)
        if not d.check('%s %s is got' % (i, p['version']), c == 0, t[-300:]):
            continue
        got.append(i)
        pc.point(pc.w * (0.4 + 0.01 * (len(got) % 10)), pc.h * 0.6)     # (somebody's there: the screen goes off after ten minutes without anybody)
        args = ' '.join(live[i]['open'].split()[1:])
        root(d, 'rm -f /tmp/app.log')
        d.opened('sh', '-c', '"exec /usr/libexec/hearth/hearth-part run %s /usr/libexec/hearth/apps/%s %s > /tmp/app.log 2>&1"' % (i, i, args))
        time.sleep(7)
        alive = root(d, 'pgrep -u chris -f "parts/%s/%s/" | wc -l; ls /run/user/1000/hearth-part-%s.failed 2>/dev/null' % (i, p['version'], i))[0].split()
        if d.check('%s opens (the Store\'s copy itself)' % i, alive and alive[0] != '0' and len(alive) == 1, root(d, 'tail -8 /tmp/app.log')[0]):
            opens.append(i)
        d.shot('app-' + i)
        root(d, 'pkill -u chris -f "parts/%s/"; sleep 1' % i)
    d.say('PARTS: %d got, %d open, of %d' % (len(got), len(opens), len(todo)))
    # ---- test versions, from the list's own part
    for e in CATALOG.get('tests', []):
        p = e.get('part') or {}
        if p.get('system') or p.get('id') in also['mustHave'] or p.get('os') not in also['os']:
            continue
        d.session('hearth-part remove ' + p['id'])
        t, c = d.session('hearth-part install %s %s "%s" %s %s %s' % (p['id'], p['version'], p['url'], p['sha256'], p['os'], p['path']), 240)
        d.check('the test version %s %s is got, and is the one that\'s used' % (p['id'], p['version']), c == 0 and p['version'] in d.session('hearth-part path %s /usr/libexec/hearth/apps/%s' % (p['id'], p['id']))[0], t[-300:])
        d.session('hearth-part remove ' + p['id'])
    # ---- one of Hearth's helpers that run as root, from the signed list, and back
    used = lambda i: root(d, '/usr/libexec/hearth/hearth-system-part path %s /usr/libexec/nimbus/%s' % (i, i))[0].strip()
    i = 'hearth-storage-helper'
    t, c = admin(d, 'system-part-install', i, limit=200)
    got_it = json.loads(root(d, '/usr/libexec/hearth/hearth-system-part status')[0] or '{}').get(i, {})
    d.check('a system part made for Debian is put in and used', c == 0 and got_it.get('version') and '/var/lib/hearth/system-parts' in used(i), t + str(got_it))
    t, c = admin(d, 'system-part-remove', i)
    d.check('and the built-in one is back', c == 0 and used(i).startswith('/usr/libexec/nimbus'), t)
    # Home server's helper only when it knows this Hearth (also-for.json, mustHave): the list's own copy is fetched and read here to know which.
    i = 'hearth-home-server-helper'
    p, (f, word) = next(e['part'] for e in CATALOG['apps'] if e.get('part', {}).get('id') == i), also['mustHave'][i]
    with tarfile.open(fileobj=io.BytesIO(urllib.request.urlopen(p['url'], timeout=60).read())) as copy:
        knows = any(word.encode() in copy.extractfile(m).read() for m in copy.getmembers() if m.isfile() and m.name.split('/')[-1] == f)
    t, c = admin(d, 'system-part-install', i, limit=200)
    if knows:
        d.check('the Home server helper %s knows this Hearth: put in and used' % p['version'], c == 0 and '/var/lib/hearth/system-parts' in used(i), t)
        admin(d, 'system-part-remove', i)
    else:
        d.check('the Home server helper %s doesn\'t know this Hearth: refused in plain words' % p['version'], c != 0 and "doesn't know this Hearth yet, so nothing changed" in t, t)
    d.check('and Home server uses the built-in one', used(i).startswith('/usr/libexec/nimbus'), used(i))
    # ---- ones that must not be put in say why, and what's here stays
    for i in also['mustHave']:
        p = live.get(i, {}).get('part')
        if p:
            t, c = d.session('hearth-part install %s %s "%s" %s %s %s' % (i, p['version'], p['url'], p['sha256'], p['os'], p['path']), 240)
            d.say('%s %s from the live list: %s' % (i, p['version'], 'fits' if c == 0 else t.strip()[-160:]))
            if c == 0:
                d.session('hearth-part remove ' + i)
            else:
                d.check('%s is refused in plain words' % i, 'can\'t run on this Hearth' in t and 'Nothing changed' in t, t)
    # ---- an older version, then Update all, then back
    old = json.load(open('old-catalog.json')) if os.path.exists('old-catalog.json') else {'apps': []}
    op = next((e['part'] for e in old['apps'] if e.get('part', {}).get('id') == 'hearth-task-manager'), None)
    np = live.get('hearth-task-manager', {}).get('part')
    if d.check('there\'s an older Task Manager to start from', bool(op and np and op['version'] != np['version'])):
        d.session('hearth-part remove hearth-task-manager')
        t, c = d.session('hearth-part install hearth-task-manager %s "%s" %s %s %s' % (op['version'], op['url'], op['sha256'], op['os'], op['path']), 200)
        now = 'cat %s/hearth-task-manager/part.json' % APPS
        d.check('the older one is in', c == 0 and op['version'] in root(d, now)[0], t[-300:])
        # (Hearth Link in the system is often newer than the live list's; here it counts as an old one, so there's always one to bring)
        root(d, """sed 's/"hearth-link": *"[0-9.]*"/"hearth-link": "1.18.1"/' /usr/share/hearth/store/also-for.json > /tmp/also.json; chmod 644 /tmp/also.json; mount --bind /tmp/also.json /usr/share/hearth/store/also-for.json""")
        pc.point(pc.w * 0.3, pc.h * 0.5)
        for _ in range(3):
            t, c = d.session('hearth-store-app --update-all', 500)
            pc.point(pc.w * 0.5, pc.h * 0.5)
            d.say('update all ended with: ' + (lines(t) or [''])[-1][:300])
            if "couldn't be looked at" not in t:
                break
            # (it says the list couldn't be had: tried again, as it asks; "nothing to update" without having looked was told as true once)
            d.check('Update all says so when it couldn\'t look, and fails', c != 0, t[-300:])
            time.sleep(30)
        said = [json.loads(x) for x in lines(t) if x.startswith('{')]
        for x in said:
            if x.get('state') in ('done', 'error', 'skipped'):
                d.say('update all: %s %s %s' % (x.get('app'), x['state'], x.get('note', '')))
        have = json.loads(root(d, now)[0])
        if have['version'] != np['version']:
            d.say('update all, all it said: ' + ' | '.join(lines(t))[:1500])
            d.say('the list now: ' + d.session('curl -sS -m 20 -o /dev/null -w "%{http_code} in %{time_total} s" https://hearthos.fun/store/catalog.json; ls -l ~/.cache/hearth/store 2>&1 | tail -4; date')[0][-400:])
        d.check('Update all brings the newest', have['version'] == np['version'], str(have)[:300])
        bad = [x for x in said if x.get('state') == 'error' and 'can\'t run on this Hearth' not in x.get('note', '')]
        d.check('and nothing in it went wrong', bool(said) and not bad, str(bad)[:600])
        # remote play: Hearth Link is a service, so its newer copy is the one that runs from its next start
        v = root(d, 'sed -n "s/.*\\"version\\": *\\"\\([0-9.]*\\)\\".*/\\1/p" %s/hearth-link/part.json' % APPS)[0].strip()
        d.check('Hearth Link was updated too', v == live['hearth-link']['part']['version'], v)
        d.session('systemctl --user daemon-reload; systemctl --user restart hearth-link', 30)
        d.check('and its new copy is what runs, and goes on running', pc.until('sleep 8; pgrep -u chris -f "parts/hearth-link/%s/hearth-link serve"' % v, 60, 2), d.session('systemctl --user cat hearth-link; systemctl --user status hearth-link; tail -8 ~/.local/state/hearth/log/hearth-link.log')[0][-900:])
        t, c = d.session('hearth-store-app --update-all', 300)
        d.check('a second time there\'s nothing left to do', c == 0 and '"updated":0' in t.replace(' ', '') and '"failed":0' in t.replace(' ', ''), t[-400:])
        t, c = d.session('hearth-part previous hearth-task-manager')
        d.check('back to the version before', c == 0 and op['version'] in root(d, now)[0], t)
    # ---- removed: the copy goes to the Trash, the person's own files stay
    d.session('mkdir -p ~/.config/hearth-keep && echo mine > ~/.config/hearth-keep/file; hearth-part remove hearth-task-manager')
    d.check('removed, and the built-in one is back', root(d, 'ls -d %s/hearth-task-manager 2>/dev/null | wc -l' % APPS)[0].strip() == '0' and d.session('cat ~/.config/hearth-keep/file')[0].strip() == 'mine')
    pc.point(pc.w * 0.3, pc.h * 0.4)
    time.sleep(2)
    d.windows_closed()
    d.by_name('task manager', 'task-manager-in-menu')
    time.sleep(6)
    d.shot('task-manager')
    d.check('Task Manager still opens', pc.shows('Processes', 'Run new task'), pc.words[:300])


# ================================================================ store-claude
def store_claude(d):
    """Claude, the way the owner gets it: Get Claude (Settings › Claude) runs hearth-claude, which takes Anthropic's own package."""
    pc = d.pc
    d.by_name('get claude')
    time.sleep(8)
    d.shot('get-claude')
    d.check('Get Claude opens its page in Settings', pc.shows('Claude Desktop', 'Install'), pc.words[:400])
    d.windows_closed()
    t, c = d.session('hearth-claude install', 900)
    if not d.check('Claude Desktop is got from Anthropic', c == 0, t[-600:]):
        return
    s = json.loads(lines(t)[-1])
    d.say('Claude: ' + json.dumps(s)[:700])
    exe = d.HOME + '/.local/opt/claude-desktop/claude-desktop'
    t = root(d, '/usr/lib/ld-linux-x86-64.so.2 --list %s | grep "not found"' % exe)[0]
    d.check('every library it asks for is here', not t.strip(), t)
    t = d.session('busctl --user list')[0]
    d.check('saved passwords and notifications are there for it', 'org.freedesktop.secrets' in t and 'org.freedesktop.Notifications' in t, t[-900:])
    # its menu entry, as a person: the sign-in page on the screen (nobody signs in)
    root(d, ': > %s/claude-args; chown chris: %s/claude-args' % (d.HOME, d.HOME))
    root(d, 'sed -i "s#^exec #echo \\"\\$*\\" >> %s/claude-args; exec #" %s/.local/bin/claude-desktop; cat %s/.local/bin/claude-desktop' % (d.HOME, d.HOME, d.HOME))
    pc.point(pc.w * 0.4, pc.h * 0.4)
    # (the menu looks through the apps again a moment after one was put in: how long that took is said)
    for n in range(1, 6):
        pc.key('meta_l')
        time.sleep(2)
        pc.type('claude')
        time.sleep(3)
        d.shot('claude-in-menu')
        if not pc.shows('Get Claude'):
            break
        pc.key('esc', 'esc')
        time.sleep(4)
    d.check('the menu has Claude instead of Get Claude', not pc.shows('Get Claude'), pc.words[:300])
    d.say('the menu had it at look %d' % n)
    pc.key('ret')
    d.check('it starts from the app menu', d.running('claude-desktop.*type=renderer', 90), root(d, 'ps -u chris -o args= | tail -8')[0])
    seen = False
    for _ in range(12):
        time.sleep(6)
        pc.see('pages/claude')
        seen = pc.shows('sign in', 'log in', 'get started', 'continue with')
        if seen:
            break
    d.shot('claude-sign-in')
    d.check('its window shows the sign-in page', seen, pc.words[:500])
    t = root(d, 'for p in $(pgrep -u chris -f "claude-desktop.*type=renderer"); do grep -E "^(Seccomp|NSpid):" /proc/$p/status | tr "\\n\\t" "  "; readlink /proc/$p/ns/user; done; readlink /proc/$(pgrep -u chris -x quickshell | head -1)/ns/user; pgrep -a -u chris -f no-sandbox')[0]
    d.check('its pages are in Chromium\'s sandbox', 'Seccomp: 2' in t and '--no-sandbox' not in t and len(set(x for x in t.split() if x.startswith('user:'))) > 1, t)
    # its welcome page's one button: the sign-in itself (nobody signs in)
    p = pc.find('Get started')
    if p:
        pc.click(*p)
        time.sleep(12)
        d.shot('claude-sign-in-next')
        d.say('after Get started: ' + pc.words[:300])
        pc.run('pkill -u chris firefox')
    # the bar has the apps' own icons on a screen wider than this small one (Islands.qml, as on Debian)
    o = 'o=$(wlr-randr | head -1 | cut -d" " -f1); wlr-randr --output $o '
    old = d.session('wlr-randr | grep current')[0]
    d.session(o + '--custom-mode 1920x1080')
    root(d, 'pkill -u chris -f opt/claude-desktop; sleep 4')      # (it looks for a tray when it starts)
    d.opened(d.HOME + '/.local/bin/claude-desktop')
    tray = 'busctl --user get-property org.kde.StatusNotifierWatcher /StatusNotifierWatcher org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems'
    for _ in range(10):
        time.sleep(4)
        t, c = d.session(tray)
        if c == 0 and not t.strip().endswith(' 0'):
            break
    root(d, "su chris -c 'XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -m1 -E \"^wayland-[0-9]+$\") grim -g \"960,0 960x60\" /tmp/tray.png'")
    d.check('its icon is in the tray of a full-size screen', c == 0 and not t.strip().endswith(' 0'), t + ' | ' + old + ' | ' + d.session('wlr-randr | grep current')[0])
    d.session(o + '--custom-mode %dx%d' % (pc.w, pc.h))
    time.sleep(4)
    # ---- the link that browser sign-in comes back with
    d.check('claude:// is its', 'laude' in d.session('xdg-mime query default x-scheme-handler/claude')[0])
    root(d, 'printf "<title>back</title><body style=margin:0><a href=claude://hearth-test style=\'display:block;font:60px sans-serif;padding:200px\'>Back to Claude</a>" > %s/link.html; chown chris: %s/link.html; : > %s/claude-args; chown chris: %s/claude-args' % (d.HOME, d.HOME, d.HOME, d.HOME))
    d.opened('hearth-browser', 'file://%s/link.html' % d.HOME)
    time.sleep(14)
    p = pc.find('Back to Claude')
    if d.check('Hearth Browser shows the page', p is not None, pc.words[:300]):
        pc.click(*p)
        time.sleep(4)
        d.shot('claude-link')
        b = pc.find('Open Link')      # (it asks whether this page may open Claude)
        if not b:
            b = pc.find('Always allow')      # (its button is right under this line)
            b = b and (b[0] + 348, b[1] + 46)
        if d.check('the browser asks to open Claude, by its name', b and pc.shows('with Claude'), pc.words[:300]):
            pc.click(*b)
            time.sleep(3)
            d.shot('claude-link-pressed')
        d.check('its link comes back to Claude', pc.until('grep -q claude://hearth-test %s/claude-args' % d.HOME, 15, 1), root(d, 'cat %s/claude-args' % d.HOME)[0] + pc.words[:300])
        d.say('asked for without the browser: ' + d.session('ls -la /usr/libexec/gio-launch-desktop /usr/lib/gio-launch-desktop; grep -n Exec ~/.local/share/applications/com.anthropic.Claude.desktop; timeout 10 gio open claude://hearth-direct; echo "code $?"; sleep 3; cat ~/claude-args; cat ~/.local/bin/claude-desktop', 40)[0][-900:])
    # ---- the daily update: an older one is made of it, and the timer's own service brings the newest
    root(d, 'pkill -u chris -f opt/claude-desktop; pkill -u chris firefox; sleep 4')
    d.check('the daily look is on', 'hearth-claude-update' in d.session('systemctl --user list-timers --all')[0], d.session('systemctl --user list-timers --all')[0])
    st = d.HOME + '/.local/share/nimbus/claude.json'
    v = json.loads(root(d, 'cat ' + st)[0]).get('version')
    root(d, "sed -i 's/\"version\": *\"%s\"/\"version\": \"0.0.1\"/' %s" % (v, st))
    d.session('systemctl --user start hearth-claude-update.service', 600)
    d.check('the daily update brings the newest (%s)' % v, pc.until("grep -q '\"version\": *\"%s\"' %s" % (v, st), 300, 5), root(d, 'cat %s; tail -5 %s/.local/state/hearth/log/hearth-claude-update.log' % (st, d.HOME))[0])
    # ---- Claude Code, and Hearth Helper for both
    t, c = d.session('hearth-claude install-code', 400)
    d.check('Claude Code is put in by Anthropic\'s installer', c == 0, t[-500:])
    t, c = d.session('~/.local/bin/claude --version')
    d.check('and starts', c == 0 and 'Claude Code' in t, t)
    p = next(e['part'] for e in CATALOG['apps'] if e.get('part', {}).get('id') == 'hearth-helper')
    t, c = d.session('hearth-part install hearth-helper %s "%s" %s %s %s && $(hearth-part path hearth-helper /x) setup-claude' % (p['version'], p['url'], p['sha256'], p['os'], p['path']), 200)
    conf = d.HOME + '/.config/Claude/claude_desktop_config.json'
    d.check('Hearth Helper is added to Claude', c == 0 and 'hearth-helper' in root(d, 'cat ' + conf)[0], t[-400:])
    ask = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}'
    t, c = d.session("(echo '%s'; sleep 3) | sh -c 'exec \"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper)\" connector'" % ask, 20)
    d.check('and answers it the way Claude asks', '"serverInfo"' in t, t[-400:])
    # ---- off again: chats and settings stay
    t, c = d.session('hearth-claude remove')
    d.check('removing it keeps chats and settings', c == 0 and root(d, 'ls -d %s/.local/opt/claude-desktop %s/.local/bin/claude-desktop 2>/dev/null | wc -l; ls %s | wc -l' % (d.HOME, d.HOME, conf))[0].split() == ['0', '1'], t[-300:])


# ================================================================ store-bad
def store_bad(d):
    pc = d.pc
    # A harmless one first, which has to come through all of this.
    t, c = admin(d, 'system-part-install', 'syncthing')
    d.check('a good one is put in', c == 0 and extra_version(d, 'syncthing'), t)
    d.say('a minute, until it counts as harmless')
    d.check('it does', pc.until('grep -q "proven\\": \\"[^\\"]" /data/system/extras/state.json', 100, 3), root(d, 'cat /data/system/extras/state.json /run/log/extras.log')[0])
    # One whose service stops the PC dead a moment after it starts. Its list is the test's own, over the system's.
    root(d, '''mkdir -p /tmp/bad/bad-1 && printf '#!/bin/sh\\n[ "$1" = version ] && exit 0\\nsleep 6; echo 1 > /proc/sys/kernel/sysrq; echo b > /proc/sysrq-trigger\\n' > /tmp/bad/bad-1/bad && chmod 755 /tmp/bad/bad-1/bad && tar -C /tmp/bad -czf /tmp/bad.tar.gz bad-1''')
    root(d, r'''python3 - <<'P'
import hashlib, json
b = open('/tmp/bad.tar.gz', 'rb').read()
l = json.load(open('/usr/share/hearth/store/extras.json'))
l['extras'].append({"id": "bad", "name": "Bad", "part": {"id": "bad", "version": "1", "os": "scratch", "path": "bad", "system": True, "url": "https://example.invalid/bad.tar.gz", "sha256": hashlib.sha256(b).hexdigest(), "size": len(b)},
    "put": {"strip": 1, "commands": {"badly": "bad"}, "check": ["badly", "version"], "start": ["badly.service"], "services": {"badly.service": "[Service]\nExecStart=@here@/bad\nRestart=always\n"}}})
json.dump(l, open('/tmp/extras.json', 'w'))
P
mount --bind /tmp/extras.json /usr/share/hearth/store/extras.json''')
    pc.run('(hearth-extra install bad --file /tmp/bad.tar.gz </dev/null >/dev/null 2>&1 &)', 10)
    starts = 0
    for n in range(1, 4):
        if not again(d, off=False):
            return
        starts = n
        # used only once the screen is up; then it stops the PC, or is left off
        time.sleep(3)
        off = d.pc.until('grep -q "Bad 1 is left off" /run/log/extras.log', 25, 1) if d.pc.p.poll() is None else False
        d.say('start %d: %s' % (n, 'it was left off' if off else 'it stopped the PC again' if d.pc.p.poll() is not None else 'on'))
        if off:
            break
    d.check('the PC starts every time, and by the third start leaves it off', off and starts <= 3, root(d, 'cat /run/log/extras.log /data/system/extras/state.json')[0] if d.pc.p.poll() is None else '')
    d.check('it isn\'t used any more', d.pc.until('sleep 12; ! pgrep -f extras/at/bad && [ ! -e /usr/local/bin/badly ]', 40))
    d.check('the good one is', d.pc.until('[ -x /usr/bin/syncthing ]', 20), root(d, 'hearth-extra status')[0])
    d.check('the Store is told', '"bad":["1"]' in root(d, 'hearth-extra status | tr -d " "')[0])
    t, c = root(d, 'hearth-extra remove bad')
    d.check('and it comes off completely', c == 0 and root(d, 'ls -d /data/system/extras/bad /run/systemd/system/badly.service 2>/dev/null | wc -l')[0].strip() == '0', t)
    # Another system under it (its parts say other versions): what's installed is still there.
    os.makedirs('other/usr/share/hearth', exist_ok=True)
    open('other/usr/share/hearth/parts.json', 'w').write('{"kernel": "another", "mesa": "one"}\n')
    subprocess.run('cd other && find . | cpio -o -H newc -R 0:0 --quiet | gzip -1 > ../other.gz', shell=True, check=True)
    if again(d, extra='other.gz'):
        d.check('it really is another system', 'another' in root(d, 'cat /usr/share/hearth/parts.json')[0])
        d.check('and what was installed is there', d.pc.until('[ -x /usr/bin/syncthing ] && syncthing --version', 60, 2), root(d, 'cat /run/log/extras.log')[0])


def winkey(d):
    '''(only on hearth/stick-try) The Windows key, over and over: when it doesn't open the menu, what the call said.'''
    pc = d.pc
    root(d, 'cp /usr/bin/hearth-mantel-ipc /tmp/real-ipc; chmod 755 /tmp/real-ipc; : > /tmp/ipc.log; chmod 666 /tmp/ipc.log; cat > /tmp/ipc <<\'E\'\n#!/bin/sh\ncase "$*" in *"launcher toggle"*) t=$(date +%s.%N); o=$(/tmp/real-ipc "$@" 2>&1); c=$?; echo "$t to $(date +%s.%N) code $c: $o" >> /tmp/ipc.log; exit $c;; esac\nexec /tmp/real-ipc "$@"\nE\nchmod 755 /tmp/ipc; mount --bind /tmp/ipc /usr/bin/hearth-mantel-ipc')
    calls = lambda: int(root(d, 'wc -l < /tmp/ipc.log')[0].strip() or 0)
    lost = {}
    for n in range(100):
        how = ('plain', 'alt-f4 first', 'an app closed', 'part removed', 'busy')[n % 5]
        if how == 'alt-f4 first':
            d.windows_closed()
        elif how == 'an app closed':
            d.opened('hearth-calculator')
            time.sleep(4)
            d.windows_closed()
        elif how == 'part removed':
            d.session('mkdir -p ~/.local/share/applications; printf "[Desktop Entry]\\nType=Application\\nName=X%d\\nExec=true\\n" > ~/.local/share/applications/x.desktop; rm -f ~/.local/share/applications/x.desktop' % n)
            time.sleep(2)
            d.windows_closed()
        elif how == 'busy':
            root(d, 'for i in 1 2 3 4 5 6; do timeout 9 sh -c "while :; do :; done" & done')
            time.sleep(1)
        before = calls()
        pc.key('meta_l')
        took = time.time()
        while time.time() - took < 6 and not d.menu_shown():
            time.sleep(0.3)
        up, after = d.menu_shown(), calls()
        if not up or after != before + 1:
            lost.setdefault(how, []).append(n)
            d.say('LOST %d (%s): the menu is %s, calls %d; %s; %s' % (n, how, 'up' if up else 'not up', after - before, root(d, 'tail -3 /tmp/ipc.log')[0][-300:], d.session('timeout 8 /tmp/real-ipc call focus state')[0][-200:]))
        if up:
            pc.key('esc')
            time.sleep(1)
            if d.menu_shown():
                d.say('LOST %d: Esc left it open' % n)
                d.session('/tmp/real-ipc call launcher close')
        time.sleep(1.2)
    d.check('the Windows key opened the menu 100 times of 100', not lost, lost)


def run(day):
    d = Day(day)
    import home_day
    {**home_day.PARTS, 'store': store, 'store-open': store_open, 'store-server': store_server, 'store-claude': store_claude, 'store-parts': store_parts, 'store-bad': store_bad, 'store-winkey': winkey}[day.PART](d)
