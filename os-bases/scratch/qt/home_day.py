"""Home server, as it runs on somebody's PC (store_day.py's parts store-home, store-home-apps, store-home-ai): every step goes through
hearth-home-server, which is what Settings asks, as the person at the desktop.   What each needs here is in ../apps/HOME-SERVER.md.
store-home       a second drive set up; folders shared, a person let in, tried as another PC would; snapshots; a backup and a restore;
                 alerts and power; all of it again after the PC was off
store-home-apps  Jellyfin; Nextcloud, Home Assistant and Vaultwarden; ntfy, Navidrome and Immich; folder sync; off and on
store-home-more  a mirror, and half of it missing; a backup to somewhere else through rclone, and one from another device; the home's DNS;
                 UrBackup; Server mode's dashboard; a UPS (a pretend one) whose battery runs low: the PC turns itself off cleanly
store-home-ai    Ollama with a small model that answers; ComfyUI with PyTorch for the processor; voices"""
import json
import time

import store_day
from store_day import admin, again, lines, root

TOOL = 'python3 /usr/share/nimbus/desktop/shell/'
WORDS = 'only for this test 1'


def ask(d, words, stdin='', limit=300, tool='hearth-home-server'):
    """What Settings asks, from the person's own desktop (so the helper's rule for administrators at the PC counts). (its answer, all it said)"""
    body = "export HEARTH_INPUT='%s'\n%s%s %s > /home/chris/said 2>&1; echo $? > /home/chris/code\n" % (stdin.replace("'", "'\\''"), TOOL, tool, words)
    root(d, "cat > /home/chris/ask.sh <<'ASK'\n%sASK\nrm -f /home/chris/code; chown chris: /home/chris/ask.sh" % body)
    d.opened('sh', '/home/chris/ask.sh')
    d.pc.until('[ -s /home/chris/code ]', limit, 1)
    said = root(d, 'cat /home/chris/said; echo; cat /home/chris/code')[0]
    for l in reversed(lines(said)):
        if l.startswith('{'):
            try:
                return json.loads(l), said
            except ValueError:
                break
    return {}, said


def ok(d, what, words, stdin='', limit=300, tool='hearth-home-server', more=lambda v: True):
    v, said = ask(d, words, stdin, limit, tool)
    d.check(what, v and 'error:' not in said and more(v), said[-700:])
    return v


def put_in(d, *names):
    for n in names:
        t, c = admin(d, 'system-part-install', n)
        d.check('%s is put in' % n, c == 0, t)


def log(d, unit, user=False):
    return (d.session('systemctl --user status %s | head -5; tail -12 ~/.local/state/hearth/log/%s.log' % (unit, unit)) if user else root(d, 'systemctl status %s | head -6; journalctl -u %s -n 14 --no-pager' % (unit, unit)))[0][-1100:]


def signed_in(d):
    """After a restart somebody may have to sign in; their own servers start a minute after that, as on Debian."""
    up = '[ -e /run/user/1000/hearth-shell-up ]'
    if not d.pc.until(up, 45):
        d.say('it waits for somebody to sign in')
        d.pc.type(d.PASSWORD)
        d.pc.key('ret')
    return d.check('and the person is signed in', d.pc.until(up, 90), root(d, 'ls /run/user; tail -4 /run/log/greeter.log')[0])


# ================================================================ store-home
def home(d):
    pc = d.pc
    put_in(d, 'restic')
    # ---- a second drive, the way Settings asks: what it would do first, then both confirmations
    disk = root(d, 'lsblk -dnbo NAME,SIZE | awk "\\$2==8589934592 {print \\$1; exit}"')[0].strip()
    if not d.check('the PC has a second, empty drive', disk):
        return
    p = ok(d, 'it can be picked', 'format-plan /dev/' + disk, more=lambda v: v.get('canFormat'))
    own = root(d, 'findmnt -no SOURCE /var/lib | sed "s#\\[.*##; s#^/dev/##; s#[0-9]*\\$##"')[0].strip()
    v, said = ask(d, 'format-plan /dev/' + own)
    d.check('the PC\'s own drive can\'t be picked', v.get('canFormat') is False, '%s %s' % (own, said))
    v = ok(d, 'what setting it up would do is said first', 'format', json.dumps({'device': '/dev/' + disk, 'use': 'storage', 'label': 'Big', 'token': p.get('token'), 'confirm1': True, 'confirm2': p.get('confirm'), 'dryRun': True}), more=lambda v: v.get('dryRun') and len(v.get('steps') or []) > 5)
    ok(d, 'the drive is set up', 'format', json.dumps({'device': '/dev/' + disk, 'use': 'storage', 'label': 'Big', 'token': p.get('token'), 'confirm1': True, 'confirm2': p.get('confirm')}), more=lambda v: v.get('done'))
    d.check('and has its place', pc.until('findmnt -n /var/mnt/Big | grep btrfs', 20), root(d, 'cat /etc/fstab; findmnt | tail -20')[0])
    # ---- shared folders
    root(d, 'mkdir -p /var/mnt/Big/Films /home/chris/Papers; echo a film > /var/mnt/Big/Films/film.txt; echo a letter > /home/chris/Papers/letter.txt; echo mine > /home/chris/Papers/.hidden; chown -R chris: /var/mnt/Big /home/chris/Papers')
    films = ok(d, 'a folder on that drive is shared', 'share-add /var/mnt/Big/Films Films').get('share', {}).get('id', '')
    papers = ok(d, 'one in the person\'s own files too', 'share-add /home/chris/Papers Papers').get('share', {}).get('id', '')
    ok(d, 'the sharing password is set', 'smb-password', WORDS)
    root(d, 'echo from afar > /tmp/afar.txt')
    smb = lambda who, share, words: root(d, "smbclient //127.0.0.1/%s -U '%s%%%s' -m SMB3 -c '%s'" % (share, who, WORDS, words), 40)[0]
    d.check('Samba runs', pc.until('pgrep -x smbd', 30), log(d, 'smbd'))
    time.sleep(3)
    t = smb('chris', 'Films', 'get film.txt /tmp/film; put /tmp/afar.txt no.txt')
    d.check('another PC can read it, and not write', root(d, 'cat /tmp/film')[0].strip() == 'a film' and 'DENIED' in t.upper(), t)
    ok(d, 'writing is turned on', 'share-set %s write on' % films, more=lambda v: v.get('changed'))
    time.sleep(2)
    t = smb('chris', 'Films', 'put /tmp/afar.txt new.txt')
    d.check('then it can write, and the file is the person\'s', root(d, 'stat -c %U /var/mnt/Big/Films/new.txt')[0].strip() == 'chris', t)
    smb('chris', 'Films', 'del new.txt')
    d.check('what\'s deleted from there is in the recycle bin', '1' == root(d, 'find /var/mnt/Big/Films/.hearth-recycle -name new.txt | wc -l')[0].strip(), root(d, 'find /var/mnt/Big/Films')[0])
    d.check('hidden files aren\'t shown', '.hidden' not in smb('chris', 'Papers', 'ls'))
    d.check('nobody gets in without the password', 'DENIED' in root(d, 'smbclient //127.0.0.1/Films -N -m SMB3 -c ls; smbclient //127.0.0.1/Films -U chris%wrongwrong -m SMB3 -c ls')[0].upper().replace('LOGON_FAILURE', 'DENIED'))
    # ---- a person who can only share
    ok(d, 'a person is added', 'person-add dad', WORDS)
    ok(d, 'and let in to one folder', 'person-access dad %s read' % films)
    time.sleep(2)
    t = smb('dad', 'Films', 'get film.txt /tmp/film2; put /tmp/afar.txt dads.txt') + smb('dad', 'Papers', 'ls')
    d.check('they can read that one, not write, and not open the other', root(d, 'cat /tmp/film2')[0].strip() == 'a film' and root(d, 'ls /var/mnt/Big/Films/dads.txt')[1] != 0 and 'letter.txt' not in t, t)
    d.check('they can\'t sign in to the PC', root(d, 'getent passwd dad | cut -d: -f7')[0].strip().endswith(('nologin', 'false')))
    # ---- snapshots (a Btrfs drive)
    ok(d, 'snapshots are on for it', 'share-set %s snapshots on' % films)
    ok(d, 'and at all', 'set snapshots on')
    root(d, 'systemctl start hearth-home-server-snapshots.service', 90)
    s = {}
    for _ in range(10):
        time.sleep(3)
        s, _said = ask(d, 'snapshots ' + films)
        if s.get('snapshots'):
            break
    if d.check('a snapshot is taken', s.get('snapshots'), '%s %s' % (s, log(d, 'hearth-home-server-snapshots'))):
        root(d, 'rm /var/mnt/Big/Films/film.txt')
        r = ok(d, 'the folder as it was is brought back beside it', 'restore %s %s' % (films, s['snapshots'][0]['name']))
        d.check('with the file deleted since', pc.until('grep -q "a film" "%s/film.txt"' % r.get('dest', '/none'), 20), r)
    v, said = ask(d, 'snapshots ' + papers)
    d.check('for the PC\'s own drive it says why there are none', v.get('ok') is False and v.get('why'), said)
    # ---- a backup to that drive, its timer, and a restore
    b = ok(d, 'a backup is set up', 'backup-add', json.dumps({'name': 'Papers', 'shares': [papers], 'target': {'kind': 'drive', 'path': '/var/mnt/Big/Backups'}, 'every': 'daily', 'password': WORDS})).get('backup', {}).get('id', '')
    if b:
        ok(d, 'it\'s started', 'backup-now ' + b)
        snaps = {}
        for _ in range(20):
            time.sleep(4)
            snaps, _said = ask(d, 'backup-snapshots ' + b)
            if snaps.get('snapshots'):
                break
        if d.check('the backup is made', snaps.get('snapshots'), '%s %s' % (snaps, root(d, 'cat /var/lib/hearth/home-server-backups.json; ls /run/log | tail -40')[0])):
            r = ok(d, 'and brought back', "backup-restore %s latest /home/chris/Papers" % b)
            d.check('with the letter in it, the person\'s own', pc.until('f=$(find "%s" -name letter.txt | head -1); [ -n "$f" ] && [ "$(stat -c %%U "$f")" = chris ]' % r.get('dest', '/none'), 60, 2), r)
        d.check('its password is only root\'s to read', root(d, 'stat -c "%a %U" /etc/hearth/backup /etc/hearth/backup/*.pass | tr "\\n" " "')[0].split() == ['700', 'root', '600', 'root'], root(d, 'ls -la /etc/hearth/backup')[0])
    # ---- alerts, power, the guard
    for k in ('alertsOn', 'powerHistory', 'guardOn', 'keepAwake'):
        ok(d, '%s goes on' % k, 'set %s on' % k)
    t = root(d, 'systemctl start hearth-home-server-alerts.service hearth-home-server-power.service hearth-home-server-services.service; sleep 6; for u in alerts power services; do systemctl show -p Result -p ExecMainStatus hearth-home-server-$u.service; done', 120)[0]
    d.check('their looks run', t.count('Result=success') == 3 and t.count('ExecMainStatus=0') == 3, t + log(d, 'hearth-home-server-alerts') + log(d, 'hearth-home-server-power') + log(d, 'hearth-home-server-services'))
    timers = root(d, 'systemctl list-timers --all')[0]
    d.check('and their timers wait', all('hearth-home-server-%s' % x in timers for x in ('alerts', 'power', 'services', 'snapshots', 'backup')), timers)
    root(d, 'for i in $(seq 1 520); do echo $i > /var/mnt/Big/Films/g$i; done; chown chris: /var/mnt/Big/Films/g*')
    ok(d, 'the ransomware guard counts from 500', 'set guardLimit 500')
    time.sleep(2)
    smb('chris', 'Films', 'del g*')
    root(d, 'systemctl start hearth-home-server-services.service', 60)
    time.sleep(4)
    t = smb('chris', 'Films', 'put /tmp/afar.txt after.txt')
    d.check('500 deletes in a moment make the shares read only', 'DENIED' in t.upper(), t + root(d, 'cat /var/lib/hearth/home-server-guard.json; journalctl -q -o cat -t smbd_audit --since "5 min ago" --no-pager | wc -l; journalctl -q -t smbd_audit --no-pager | tail -3; ls /var/mnt/Big/Films | wc -l; grep -c audit /run/log/syslog.log')[0])
    ok(d, 'until the person says otherwise', 'guard-reset')
    # ---- a guard that can't see says so, in Settings, instead of "Watching" (a picture of both)
    ok(d, 'the shares as they were', 'apply')
    time.sleep(65)
    d.check('and they stay writable (what was looked at doesn\'t trip it again)', 'DENIED' not in smb('chris', 'Films', 'put /tmp/afar.txt again.txt').upper(), root(d, 'cat /var/lib/hearth/home-server-guard.json')[0])
    look = 'rm -f /var/lib/hearth/home-server-guard-check.json; systemctl start hearth-home-server-services.service; sleep 6; cat /var/lib/hearth/home-server-guard-check.json'
    t = root(d, look, 60)[0]
    d.check('the guard tried itself, and it sees', '"ok": true' in t, t)
    for name, words, before in (('guard-watching', 'Watching', 'true'), ('guard-blind', 'can\'t see changes', "sed -i 's/full_audit //' /etc/samba/hearth-home-server.conf; " + look)):
        root(d, before, 60)
        d.session('quickshell ipc -p /usr/share/nimbus/desktop/shell call notify unpopAll')
        d.opened('hearth-settings-app', '--page', 'hs-safety')
        time.sleep(14)
        d.shot(name + '-top')
        for _ in range(8):
            pc.see('pages/safety')
            if pc.shows('Turn shares read only', 'shares read only after'):      # (the line right under the guard's)
                break
            pc.scroll(pc.w * 0.6, pc.h * 0.6, 4)
            time.sleep(1)
        d.shot(name)
        d.check('Safety says "%s"' % words, pc.shows(words.split()[-1]) and pc.shows('Ransomware guard'), pc.words[:900])
        d.windows_closed()
    ok(d, 'and it\'s put right again', 'apply')
    v, said = ask(d, 'safety')
    d.check('the Safety page has its answers', v, said[-500:])
    v, said = ask(d, 'ups-status')
    d.check('without a UPS it says so', v and v.get('present') is not True, said[-300:])
    # ---- off, and on again
    if again(d):
        pc = d.pc
        d.check('the drive is back in its place', pc.until('findmnt -n /var/mnt/Big | grep btrfs', 70, 2), root(d, 'cat /etc/fstab; tail -5 /run/log/data-drives.log; findmnt | tail')[0])
        d.check('the shares are there again', pc.until("smbclient //127.0.0.1/Papers -U 'chris%%%s' -m SMB3 -c ls | grep letter.txt" % WORDS, 40, 2) and 'letter' not in smb('dad', 'Papers', 'ls'), log(d, 'smbd'))
        d.check('and the timers', 'hearth-home-server-backup' in root(d, 'systemctl list-timers --all')[0])
        d.check('nothing of it slowed the start', 'data-drives' not in root(d, 'cat /run/hearth/waited-for 2>/dev/null')[0])


# ================================================================ store-home-apps
OSS = (('vaultwarden', '/alive', 300), ('nextcloud', '/status.php', 600), ('homeassistant', '/manifest.json', 900))
APPS = (('ntfy', 2586, '/v1/health'), ('navidrome', 4533, '/ping'), ('immich', 2283, '/api/server/ping'))


def answers(d, port, path, limit=120):
    return d.pc.until('curl -fsS -m 4 -o /dev/null http://127.0.0.1:%d%s' % (port, path), limit, 3)


def apps(d):
    pc = d.pc
    put_in(d, 'podman', 'syncthing')
    # ---- Jellyfin: its own download, checked against its maker's checksum, as a user of its own
    ok(d, 'Jellyfin is asked for', 'app-install jellyfin')
    got = pc.until('[ -x /var/lib/hearth/apps/jellyfin/jellyfin/jellyfin ] && ! pgrep -f app-install-run', 500, 4)
    d.check('and got', got, root(d, 'cat /var/lib/hearth/home-server-apps.json')[0])
    if got:
        ok(d, 'it\'s turned on', 'set mediaOn on')
        d.check('Jellyfin answers', answers(d, 8096, '/health', 150), log(d, 'hearth-jellyfin') + root(d, 'cat /etc/systemd/system/hearth-jellyfin.service.d/hearth.conf')[0])
        d.check('not as root', root(d, 'ps -o user= -p $(pgrep -f apps/jellyfin | head -1)')[0].strip() not in ('', 'root'))
    # ---- the ones with a page of their own in Hearth's apps
    came = []
    for name, path, limit in OSS:
        v, said = ask(d, 'install ' + name, limit=limit, tool='hearth-oss-server')
        if d.check('%s is got' % name, v.get('ok', True) and 'error:' not in said and v, said[-500:]):
            ask(d, 'on ' + name, tool='hearth-oss-server')
            v, _said = ask(d, 'status', tool='hearth-oss-server')
            if d.check('%s answers' % name, answers(d, v.get(name, {}).get('port', 1), path, 240), log(d, 'hearth-' + {'homeassistant': 'home-assistant'}.get(name, name), True)):
                came.append((name, v[name]['port'], path))
    # ---- three from the list of server apps: one alone, one with your music, one made of three
    for name, port, path in APPS:
        ask(d, 'install ' + name, tool='hearth-server-apps')
        at = lambda: next((a for a in ask(d, 'list', tool='hearth-server-apps')[0].get('apps', []) if a.get('id') == name), {})
        for _ in range(60):
            time.sleep(8)
            a = at()
            if a.get('installed') or a.get('error'):
                break
        if d.check('%s is got' % name, a.get('installed'), json.dumps(a)[:500]):
            v, said = ask(d, 'set %s on on' % name, tool='hearth-server-apps')
            if d.check('%s answers' % name, answers(d, port, path, 240), said[-300:] + log(d, 'hearth-app@' + name, True)):
                came.append((name, port, path))
    v, said = ask(d, 'sync-id', limit=60)
    d.check('folder sync has this PC\'s ID', len(v.get('id') or '') > 50, said[-300:] + log(d, 'syncthing', True))
    d.say('room taken: ' + ' '.join(root(d, 'du -sh /home/chris/.local/share/hearth/containers /var/lib/hearth/apps; free -m | sed -n 2p')[0].split()))
    if again(d) and signed_in(d):
        for name, port, path in [('Jellyfin', 8096, '/health')] + came:
            d.check('%s is there again by itself' % name, answers(d, port, path, 260), d.session('systemctl --user list-timers --all; systemctl --user list-units --all | grep -i "app@\\|vault\\|cloud\\|assist"; podman ps -a')[0][-900:])
        without_anybody(d, came)


def without_anybody(d, came):
    """A home server that comes back with nobody there (serve.rs): its servers run at the login screen, are handed to the desktop that
    somebody signs in to, and go on after they sign out."""
    up = '[ -e /run/user/1000/hearth-shell-up ]'
    ok(d, 'serving without a sign-in is turned on', 'serve-always on', more=lambda v: v.get('on'))
    if not again(d):
        return
    if not d.check('nobody is signed in', not d.pc.until(up, 20)):
        return
    for name, port, path in came:
        d.check('%s answers with nobody signed in' % name, answers(d, port, path, 260), root(d, 'cat /run/log/home-servers.log; ls -la /run/user; tail -20 /home/chris/.local/state/hearth/log/servers.log')[0][-900:])
    d.say('what runs for them then: ' + ' | '.join(lines(root(d, 'ps -u chris -o args= | cut -c1-60 | sort | uniq -c | sort -rn | head -14')[0])))
    began = time.time()
    d.pc.type(d.PASSWORD)
    d.pc.key('ret')
    if d.check('signing in works as ever', d.pc.until(up, 90), root(d, 'tail -8 /run/log/greeter.log')[0]):
        d.say('it took %d s' % (time.time() - began))
        t = d.session('systemctl --user is-active dbus pipewire; busctl --user list | grep -c secrets')[0]
        d.check('with everything a desktop has', t.split()[:2] == ['active', 'active'], t)
        time.sleep(60)
        for name, port, path in came:
            d.check('%s is there for the desktop too' % name, answers(d, port, path, 200))
        d.windows_closed()
        said = d.session('quickshell ipc -p /usr/share/nimbus/desktop/shell call leave logout')
        # (it asks first when something is open. While it's going there is a desktop still, and nothing to picture: only one that stays asks)
        if not d.pc.until('! ' + up, 20):
            d.shot('sign-out')
            d.pc.key('ret')
        if d.check('signing out works', d.pc.until('! ' + up, 60), '%s | %s' % (said, d.pc.words[:400])):
            time.sleep(60)
            for name, port, path in came:
                d.check('%s goes on after signing out' % name, answers(d, port, path, 240), root(d, 'tail -20 /home/chris/.local/state/hearth/log/servers.log')[0][-700:])
    t, c = root(d, 'PKEXEC_UID=1000 /usr/libexec/nimbus/hearth-home-server-helper serve-always off; sleep 25; pgrep -u chris -c -f "session --servers|conmon"', 90)
    d.check('and off, nothing of it runs', t.strip().split('\n')[-1] == '0', t)


# ================================================================ store-home-ai
def ai(d):
    pc = d.pc
    put_in(d, 'podman')
    ok(d, 'Ollama is asked for', 'app-install ollama')
    got = pc.until('[ -x /var/lib/hearth/apps/ollama/bin/ollama ] && ! pgrep -f app-install-run', 900, 5)
    d.check('and got', got, root(d, 'cat /var/lib/hearth/home-server-apps.json')[0])
    if got:
        ok(d, 'it\'s turned on', 'set aiOn on')
        d.check('Ollama answers', answers(d, 11434, '/api/version', 90), log(d, 'hearth-ollama'))
        ok(d, 'a small model is asked for', 'ai-pull qwen2.5:0.5b')
        d.check('and got', pc.until('curl -fsS http://127.0.0.1:11434/api/tags | grep -q qwen2.5:0.5b', 500, 5), d.session('cat ~/.local/state/nimbus/*pull*')[0])
        t = root(d, """curl -fsS -m 200 http://127.0.0.1:11434/api/generate -d '{"model": "qwen2.5:0.5b", "prompt": "What is the capital of France? One word.", "stream": false}'""", 220)[0]
        d.check('the model answers', 'paris' in t.lower(), t[:500])
        d.check('nobody else on this network can ask it', 'drop' in root(d, 'nft list table inet hearth_home_server')[0] or '0.0.0.0' not in root(d, 'ss -ltn | grep 11434')[0], root(d, 'nft list table inet hearth_home_server; ss -ltn')[0])
    # ---- voices: a container of its own
    ok(d, 'voices are asked for', 'voices-install')
    for _ in range(80):
        time.sleep(10)
        v, said = ask(d, 'home-ai')
        k = v.get('voices') or v.get('kokoro') or {}
        if k.get('installed') or k.get('error'):
            break
    if d.check('and got', k.get('installed'), str(k)[:600]):
        ok(d, 'they\'re turned on', 'set voicesOn on')
        d.check('voices answer', answers(d, 8880, '/health', 200), log(d, 'hearth-kokoro', True))
    # ---- ComfyUI: Python's own room for it, with PyTorch for the processor (the graphics card's is several GB more; no card here)
    root(d, 'sed "s#whl/cu128#whl/cpu#" /usr/share/nimbus/desktop/shell/hearth-home-server > /tmp/hhs && chmod 755 /tmp/hhs && mount --bind /tmp/hhs /usr/share/nimbus/desktop/shell/hearth-home-server')
    d.check('Python can make a room of its own for an app', d.session('python3 -m venv /tmp/room && /tmp/room/bin/pip --version', 90)[1] == 0, d.session('python3 -c "import ensurepip, venv"')[0])
    ok(d, 'pictures are asked for', 'pictures-install')
    for _ in range(120):
        time.sleep(10)
        v, said = ask(d, 'home-ai')
        k = v.get('pictures') or v.get('comfyui') or {}
        if k.get('error') or (k.get('installed') and not k.get('installing')):
            break
    if d.check('and got', k.get('installed') and not k.get('error'), '%s | %s | %s' % (k.get('error'), k.get('step'), root(d, 'df -h /home | tail -1')[0])):
        d.session('mkdir -p ~/.config; grep -q -- --cpu ~/ComfyUI/hearth-args 2>/dev/null')
        ok(d, 'they\'re turned on', 'set picturesOn on')
        up = answers(d, 8188, '/system_stats', 200)
        t = log(d, 'hearth-comfyui', True)
        # (without a graphics card PyTorch ends it with these words: it got as far as asking for one)
        d.check('ComfyUI starts, and asks for the graphics card', up or 'Torch not compiled with CUDA enabled' in t or 'No CUDA GPUs' in t or 'NVIDIA driver' in t, t)
        d.say('ComfyUI: ' + ('answers' if up else 'needs a graphics card, which this PC doesn\'t have'))


# ================================================================ store-home-more
def more(d):
    import os
    put_in(d, 'restic', 'rclone', 'podman')
    # ---- a drive, then a second one as its mirror
    disks = root(d, 'lsblk -dnbo NAME,SIZE | grep -v ^zram | awk "\\$2==8589934592 || \\$2==9663676416 {print \\$1}"')[0].split()
    if not d.check('the PC has two empty drives', len(disks) == 2, disks):
        return
    # (only on hearth/stick-try) made anew again and again, by the helper from before and by today's
    real = '/usr/libexec/nimbus/hearth-home-server-helper'
    for which in ('before', 'today'):
        if which == 'before':
            root(d, 'mount --bind /usr/share/hearth/old-helper ' + real)
        lost = []
        for n in range(30):
            v, _ = ask(d, 'format-plan /dev/' + disks[0])
            a, said = ask(d, 'format', json.dumps({'device': '/dev/' + disks[0], 'use': 'storage', 'label': 'Safe', 'token': v.get('token'), 'confirm1': True, 'confirm2': v.get('confirm')}))
            if not a.get('done'):
                lost.append('%d: %s' % (n, ' '.join(said.split())[:160]))
            root(d, 'umount /var/mnt/Safe; for m in $(grep "^/dev/%s" /proc/mounts | cut -d" " -f2); do umount $m; done; sed -i "\\#/var/mnt/Safe#d" /etc/fstab; wipefs -a /dev/%s1 /dev/%s; sleep 1.3' % (disks[0], disks[0], disks[0]))
        d.say('FORMAT-LOOP %s: %d of 30 went wrong: %s' % (which, len(lost), ' ; '.join(lost)[:700]))
        if which == 'before':
            root(d, 'umount ' + real)
        else:
            d.check('a new drive opens every time, 30 of 30', not lost, lost)
    v = ok(d, 'the first can be picked', 'format-plan /dev/' + disks[0], more=lambda v: v.get('canFormat'))
    ok(d, 'and is set up', 'format', json.dumps({'device': '/dev/' + disks[0], 'use': 'storage', 'label': 'Safe', 'token': v.get('token'), 'confirm1': True, 'confirm2': v.get('confirm')}), more=lambda v: v.get('done'))
    root(d, 'mkdir -p /var/mnt/Safe/Photos /home/chris/Papers; head -c 30M /dev/urandom > /var/mnt/Safe/Photos/one; echo a letter > /home/chris/Papers/letter.txt; chown -R chris: /var/mnt/Safe /home/chris/Papers; sync')
    papers = ok(d, 'a folder is shared', 'share-add /home/chris/Papers Papers').get('share', {}).get('id', '')
    photos = ok(d, 'and one on that drive', 'share-add /var/mnt/Safe/Photos Photos').get('share', {}).get('id', '')
    v = ok(d, 'the second can be picked', 'format-plan /dev/' + disks[1], more=lambda v: v.get('canFormat'))
    ok(d, 'and is made its mirror', 'format', json.dumps({'device': '/dev/' + disks[1], 'use': 'mirror', 'target': '/var/mnt/Safe', 'token': v.get('token'), 'confirm1': True, 'confirm2': v.get('confirm')}), more=lambda v: v.get('done'))
    d.check('everything is on both', d.pc.until('btrfs filesystem df /var/mnt/Safe | grep -q "^Data, RAID1" && ! btrfs filesystem df /var/mnt/Safe | grep -q "^Data, single" && btrfs balance status /var/mnt/Safe | grep -q "No balance"', 120, 3), root(d, 'btrfs filesystem df /var/mnt/Safe; btrfs balance status /var/mnt/Safe; journalctl -u hearth-home-server-mirror -n 6')[0])
    v, said = ask(d, 'format-plan /dev/' + disks[1])
    d.check('its second drive can\'t be erased by mistake', v.get('canFormat') is False, said)
    # ---- a backup to somewhere else: rclone's way, to a server of the test's own (any cloud is another word in the same file)
    root(d, 'mkdir -p /tmp/cloud /etc/hearth/backup; chmod 700 /etc/hearth/backup; systemd-run --unit=t-cloud rclone serve webdav /tmp/cloud --addr 127.0.0.1:9009; printf "[mine]\\ntype = webdav\\nurl = http://127.0.0.1:9009\\nvendor = other\\n" > /etc/hearth/backup/rclone.conf; chmod 600 /etc/hearth/backup/rclone.conf')
    b = ok(d, 'a backup to the cloud is set up', 'backup-add', json.dumps({'name': 'Away', 'shares': [papers], 'target': {'kind': 'cloud', 'provider': 'custom', 'remote': 'mine', 'path': 'home/hearth'}, 'every': 'daily', 'password': WORDS})).get('backup', {}).get('id', '')
    made(d, b, 'the cloud', '/tmp/cloud')
    # ---- this PC as the one that keeps another device's backups (the Hearth network's own card is a pretend one here)
    root(d, 'ip link add hearth0 type dummy; ip addr add 10.77.1.2/16 dev hearth0; ip link set hearth0 up; mkdir -p /var/mnt/Safe/Devices; chown chris: /var/mnt/Safe/Devices')
    ok(d, 'backups from other devices have a place', 'receive-path /var/mnt/Safe/Devices')
    ok(d, 'and are on', 'set receiveOn on', more=lambda v: (v.get('applied') or {}).get('receive') == 'on')
    code = ok(d, 'the laptop gets its code', 'receive-add laptop').get('code', '')
    if d.check('a code', ':' in code):
        d.pc.until('ss -ltn | grep -q 10.77.1.2:8095', 30)
        b = ok(d, 'a device backs up to it', 'backup-add', json.dumps({'name': 'Laptop', 'shares': [papers], 'target': {'kind': 'hearth', 'peer': '10.77.1.2'}, 'every': 'daily', 'password': WORDS, 'code': code})).get('backup', {}).get('id', '')
        made(d, b, 'the other device', '/var/mnt/Safe/Devices')
        t = root(d, 'curl -s -o /dev/null -w "%{http_code} " http://10.77.1.2:8095/; curl -s -o /dev/null -w "%{http_code}" -u ' + code.split(':')[0] + ':wrong http://10.77.1.2:8095/')[0]
        d.check('nobody gets in without the code', t.split() == ['401', '401'], t)
    # ---- the home's DNS with the ad blocker
    t, c = root(d, '/usr/libexec/nimbus/hearth-server-dns ads on', 90)
    d.check('the ad blocker goes on', c == 0, t[-500:])
    look = """python3 -c 'import socket,struct,sys
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.settimeout(5); n=sys.argv[1]
s.sendto(struct.pack(">HHHHHH",7,256,1,0,0,0)+b"".join(bytes([len(p)])+p.encode() for p in n.split("."))+b"\\0\\0\\1\\0\\1",("10.0.2.15",53)); r=s.recv(512)
print(r[3]&15, struct.unpack(">H",r[6:8])[0], ".".join(str(x) for x in r[-4:]))' """
    up = d.pc.until(look + 'example.com | grep -q "^0 [1-9]"', 240, 4)
    d.check('it finds addresses for the house', up, log(d, 'hearth-server-dns') + root(d, 'podman ps -a; ss -lun | grep :53')[0][-500:])
    if up:
        ads = ''
        for _ in range(20):
            ads = root(d, look + 'doubleclick.net')[0].strip()
            if ads.endswith('0.0.0.0') or ads.startswith('3'):
                break
            time.sleep(5)
        d.check('and none for ads', ads.endswith('0.0.0.0') or ads.startswith('3'), ads)
        d.check('its numbers are there for the dashboard', d.pc.until('grep -q percent /run/hearth/server-dns/status.json', 60, 3), root(d, 'cat /run/hearth/server-dns/status.json')[0])
    d.check('off again', root(d, '/usr/libexec/nimbus/hearth-server-dns ads off', 60)[1] == 0 and d.pc.until('! ss -lun | grep -q "10.0.2.15:53"', 30))
    # ---- UrBackup, with its backups on the mirror
    root(d, 'mkdir -p /var/mnt/Safe/House; chown chris: /var/mnt/Safe/House')
    ask(d, 'install urbackup', tool='hearth-server-apps')
    at = lambda: next((a for a in ask(d, 'list', tool='hearth-server-apps')[0].get('apps', []) if a.get('id') == 'urbackup'), {})
    for _ in range(40):
        time.sleep(8)
        a = at()
        if a.get('installed') or a.get('error'):
            break
    if d.check('UrBackup is got', a.get('installed'), json.dumps(a)[:500]):
        ok(d, 'its backups go on the big drive', 'opt urbackup store /var/mnt/Safe/House', tool='hearth-server-apps')
        v, said = ask(d, 'set urbackup on on', tool='hearth-server-apps')
        d.check('UrBackup answers', answers(d, 55414, '/', 150), said[-300:] + log(d, 'hearth-app@urbackup', True))
        ask(d, 'set urbackup on off', tool='hearth-server-apps')
    # ---- Server mode: the dashboard instead of the desktop, and back
    ok(d, 'Server mode is turned on', 'set on on', tool='hearth-server-mode')
    v, said = ask(d, 'dash', tool='hearth-server-mode')
    d.check('the dashboard has its answers', v, said[-600:])
    ask(d, 'go server', tool='hearth-server-mode')
    up = d.pc.until('pgrep -u chris -f server-mode.qml', 60, 2)
    time.sleep(12)
    d.shot('server-mode')
    d.check('Server mode shows its dashboard', up and d.pc.shows('Storage', 'Backups', 'Play'), d.pc.words[:600] + root(d, 'tail -12 /home/chris/.local/state/nimbus/session.log 2>/dev/null')[0])
    root(d, "su chris -c 'XDG_RUNTIME_DIR=/run/user/1000 nimbus-mode desktop'", 30)
    d.check('and the desktop is back after it', d.pc.until('pgrep -u chris -f "quickshell.*desktop/shell$" && [ -e /run/user/1000/hearth-shell-up ]', 90, 2), root(d, 'ps -u chris -o args= | head -12')[0])
    # ---- half of the mirror is gone at the next start: what's on it is there to read, and Alerts says why
    ok(d, 'alerts are on', 'set alertsOn on')
    two = os.environ.get('DAY_MORE', '')
    os.environ['DAY_MORE'] = ' '.join(two.split()[:-1])
    if again(d) and signed_in(d):
        d.check('with one drive of the mirror missing, the files are there', d.pc.until('findmnt -n /var/mnt/Safe', 75, 2) and root(d, 'stat -c %s /var/mnt/Safe/Photos/one')[0].strip() == '31457280', root(d, 'cat /run/log/data-drives.log; dmesg | grep -i btrfs | tail -5')[0])
        d.check('to read only', root(d, 'findmnt -no OPTIONS /var/mnt/Safe')[0].startswith('ro'), root(d, 'findmnt -no OPTIONS /var/mnt/Safe')[0])
        root(d, 'systemctl start hearth-home-server-alerts.service; sleep 6', 60)
        t = root(d, 'cat /var/lib/hearth/home-server-alerts.json')[0]
        d.check('and Alerts says a drive is missing', 'missing' in t, t[-600:])
    os.environ['DAY_MORE'] = two
    # ---- a UPS: what Settings turns on, with a pretend one in place of the USB one
    ok(d, 'the UPS goes on', 'set ups on', more=lambda v: (v.get('applied') or {}).get('ups') == 'on')
    d.check('its files are only for root and NUT', set(root(d, 'stat -c "%a %G" /etc/nut/upsd.users /etc/nut/upsmon.conf | sort -u')[0].split()) == {'640', 'nut'}, root(d, 'ls -la /etc/nut')[0])
    root(d, """sed -i 's/driver = .*/driver = dummy-ups/; s#port = .*#port = /etc/nut/pretend.dev#' /etc/nut/ups.conf; printf 'ups.mfr: Pretend\\nups.status: OL\\nbattery.charge: 97\\nbattery.runtime: 1800\\n' > /etc/nut/pretend.dev; chgrp nut /etc/nut/pretend.dev; systemctl restart nut-driver-enumerator nut-server nut-monitor""", 60)
    seen = d.pc.until('upsc hearth@localhost ups.status | grep -q OL', 60, 2)
    d.check('it\'s watched', seen and d.pc.until('pgrep -x upsmon', 10), log(d, 'nut-driver-enumerator') + log(d, 'nut-server') + log(d, 'nut-monitor'))
    v, said = ask(d, 'ups-status')
    d.check('Settings has its charge', '97' in said, said[-300:])
    d.check('nobody else on the network can ask it', '0.0.0.0:3493' not in root(d, 'ss -ltn | grep 3493')[0], root(d, 'ss -ltn | grep 3493')[0])
    if seen:
        root(d, "sync; sed -i 's/ups.status: .*/ups.status: OB LB/; s/battery.charge: .*/battery.charge: 4/' /etc/nut/pretend.dev")
        began = time.time()
        while time.time() - began < 120 and d.pc.p.poll() is None:
            time.sleep(1)
        if d.check('the power is out and the battery low: the PC turns itself off', d.pc.p.poll() is not None, 'still on'):
            d.say('after %d s' % (time.time() - began))
            if again(d, off=False):
                d.check('it was a clean end (nothing had to be mended on the drive)', 'recovery' not in root(d, 'dmesg | grep -i "ext4.*recover\\|btrfs.*replay"')[0], root(d, 'dmesg | grep -i "ext4\\|btrfs" | tail -6')[0])
                d.check('and the UPS is watched again', d.pc.until('upsc hearth@localhost ups.mfr | grep -q Pretend', 60, 2), log(d, 'nut-server'))


def made(d, b, where, folder):
    """A backup made now, found, and brought back."""
    if not b:
        return
    ok(d, 'the backup to %s is started' % where, 'backup-now ' + b)
    snaps = {}
    for _ in range(25):
        time.sleep(4)
        snaps, _said = ask(d, 'backup-snapshots ' + b)
        if snaps.get('snapshots'):
            break
    if d.check('it\'s made', snaps.get('snapshots'), '%s %s' % (snaps, root(d, 'cat /var/lib/hearth/home-server-backups.json; ls -R %s | head -12' % folder)[0])):
        d.check('nothing readable is there', root(d, 'grep -rl "a letter" %s | wc -l' % folder)[0].strip() == '0')
        r = ok(d, 'and brought back from %s' % where, 'backup-restore %s latest /home/chris/Papers' % b)
        d.check('with the letter in it', d.pc.until('grep -rq "a letter" "%s"' % r.get('dest', '/none'), 60, 2), r)


PARTS = {'store-home-more': more, 'store-home': home, 'store-home-apps': apps, 'store-home-ai': ai}
