"""Settings' Home server, for hearth-pc-panel: its page and the five behind it. hearth-home-server, hearth-server-apps, hearth-home-panel,
hearth-server-dns and hearth-server-rules do the work and keep the settings; this asks them, and says how things are."""
import datetime
import json
import os
import re
import sys
import threading
import time

LIBEXEC = os.environ.get('HEARTH_SERVER_LIBEXEC', '/usr/libexec/nimbus')
SIZES = (100, 250, 500, 1000, 2000)
GAMES = ('minecraft', 'horizon', 'valheim', 'terraria', 'palworld')
WAITS = (('pictures', 'AI pictures wait'), ('voices', 'Voices wait'), ('downloads', 'Downloads slow down'), ('backups', 'Backups wait'), ('fans:40', 'Fans turn low'), ('phone', 'Tell my phone'))
WHENS = (('jellyfin', 'When somebody watches a movie'), ('game', 'When a game runs'), ('drive:50', 'When a drive gets hotter than 122 °F'), ('power:400', 'When the PC uses more than 400 watts'))


def pages(p):
    row, card, heading, button, switch, choice, lists, note, Fail = p.row, p.card, p.heading, p.button, p.switch, p.choice, p.lists, p.note, p.Fail
    tool = lambda name, *a: [sys.executable, os.path.join(p.HERE, name), *a]
    go = lambda id: {'id': id, 'kind': 'go', 'able': True}

    def says(cmd, sorry='The home server didn\'t answer, so nothing was changed.', **k):
        code, out, err = p.run(cmd, **k)
        last = next((l.strip() for l in reversed((out or '').splitlines()) if l.strip()), '')
        try:
            v = json.loads(last)
        except ValueError:
            v = None
        wrong = v.get('error') if isinstance(v, dict) and isinstance(v.get('error'), str) else re.sub(r'^error:\s*', '', last) if last.startswith('error:') else ''
        if code or wrong or v is None:
            raise Fail((wrong[:1].upper() + wrong[1:220]) if wrong else sorry)
        return v if isinstance(v, dict) else {}

    def maybe(cmd, **k):
        try:
            return says(cmd, '', **k)
        except Fail:
            return {}

    hs = lambda *a, **k: says(tool('hearth-home-server', *a), timeout=k.pop('timeout', 120), **k)
    apps = lambda *a, **k: says(tool('hearth-server-apps', *a), timeout=k.pop('timeout', 180), **k)
    root = lambda name, *a: says(['pkexec', os.path.join(LIBEXEC, name), *a], timeout=180)

    def gb(n):
        return p.round_gb(n, True)

    def many(n, one, more=None):
        return '%d %s' % (n, one if n == 1 else more or one + 's')

    def ago(s):
        s = max(0, time.time() - s)
        for top, div, one in ((120, 0, ''), (3600, 60, 'minute'), (172800, 3600, 'hour'), (1e12, 86400, 'day')):
            if s < top:
                return 'a minute ago' if not div else 'an hour ago' if s < 7200 and div == 3600 else '%s ago' % many(int(s // div), one)

    def clock(hm):
        h, m = (int(x) for x in hm.split(':'))
        return '%d:%02d %s' % (h % 12 or 12, m, 'AM' if h < 12 else 'PM')

    def hour(text):
        """"10 PM", "10:30 pm" or "22:30" as HH:MM; None when it isn't a time."""
        m = re.fullmatch(r'(\d{1,2})(?::(\d\d))?\s*([ap])?\.?m?\.?', text.strip().lower())
        if not m:
            return None
        h, n = int(m.group(1)), int(m.group(2) or 0)
        if m.group(3):
            if not 1 <= h <= 12:
                return None
            h = h % 12 + (12 if m.group(3) == 'p' else 0)
        return '%02d:%02d' % (h, n) if h < 24 and n < 60 else None

    def between(text):
        a = [hour(x) for x in re.split(r'\s*(?:to|until|-|–)\s*', text.strip().lower())]
        if len(a) != 2 or None in a or a[0] == a[1]:
            raise Fail('Two times, like 10 PM to 7 AM.')
        return a

    def plain(t):
        """The rules' own words, as the rest of Settings says them (°F, and a capital)."""
        t = re.sub(r'(\d+) °C', lambda m: '%d °F' % round(int(m.group(1)) * 9 / 5 + 32), t)
        t = re.sub(r'\b(\d\d:\d\d)\b', lambda m: clock(m.group(1)), t).replace('Jellyfin', 'a movie').replace(' W', ' watts')
        return t[:1].upper() + t[1:]

    WHEN = ('ask', 'away', 'always')

    def said(who, write):
        """Who may do what with a folder (You, Dad and Kit can change it)."""
        names = ['You'] + list(who)
        return '%s can %s it.' % (' and '.join([', '.join(names[:-1]), names[-1]] if len(names) > 1 else names), 'change' if write else 'look at')

    class Server(p.Page):
        every = 8.0

        def open(self):
            self.view, self.open_row, self.pick, self.busy, self.rule, self.all, self.adding = '', '', None, '', [0, 0], False, None
            self.list, self.where = [], []
            self.desk = p.Desk()

        def blocks(self):
            self.ids = {}
            out = getattr(self, 'see_' + (self.view or 'first'))()
            return ([{'back': {'folders': 'Folders and people', 'drives': 'Drives and backups', 'apps': 'Server apps and games', 'house': 'For the whole house', 'rules': 'When, and what then'}[self.view]}] if self.view else []) + out

        # -------------------------------------------------------------- the first page
        def see_first(self):
            v = p.asked(tool('hearth-home-panel', 'show'), timeout=40)
            if not v.get('services'):
                return [card(row('Home server', ('It didn\'t say how it\'s going. %s' % v.get('error', '')).strip(), button('again', 'Try again'), icon='server'))]
            self.first = v
            on, held, idle = v.get('on') is True, v.get('held') is True, not self.busy
            bad = [x for x in v['services'] if x.get('wrong')]
            since = ', for %s' % ago(v['since']).removesuffix(' ago') if v.get('since') else ''
            top = 'One moment' if self.busy else 'On%s. %s running. %s' % (since, many(v.get('running') or 0, 'thing'), 'Nothing needs you.' if not bad else '%s needs a look.' % bad[0]['name']) if on else \
                'Off. Turning it on brings back what was on before.' if held else 'Off. Turn on a service below, and it\'s on.'
            link = v.get('link') or ''
            comes = (self.desk.view() or {}).get('server_screen')       # (an older desktop doesn't know it, so the choice isn't there)
            out = [card(row('Home server', top, switch('all', on, idle and (on or held)), icon='server'),
                        row('Open it on another device', 'Only your own devices can reach it' if link else 'Turn on Files on the web, and this PC gets a link for your other devices', button('link', 'Copy the link', able=bool(link))),
                        row('Show the server screen', 'What it\'s doing, across the whole screen', *([choice('comes', ['When I ask', 'When nobody\'s here', 'Always'], WHEN.index(comes))] if comes in WHEN else []), button('screen', 'Show it')))]
            rows = []
            show = v['services'] if self.all else v['services'][:3]
            for x in show + ([] if self.all else [s for s in v['services'][3:] if s.get('wrong')]):
                i, there, lives = x['id'], x.get('installed') is True, x.get('active') is True
                sub = 'Not on this PC yet' if not there else x['wrong'] if x.get('wrong') else 'Starting, or stopped' if x.get('on') and not lives and not (x.get('sub') or '').startswith('Paused') else x.get('sub') or ''
                pic = {'movies': 'movie', 'studio': 'music', 'files': 'folder', 'chat': 'ai', 'photos': 'picture'}.get(i, 'server')
                rows.append(row(x['name'], sub, *([button('get:' + i, 'Set it up')] if not there else [button('open:' + i, 'Open', able=lives or not x.get('open')), switch('on:' + i, x.get('on') is True, idle)]), icon=pic))
            rest = v['services'][3:]
            if rest:
                rows.append(row(', '.join(x['name'] for x in rest[:-1]) + (' and ' if len(rest) > 1 else '') + rest[-1]['name'] if not self.all else 'All of them',
                                '%d on' % sum(1 for x in rest if x.get('on')) if not self.all else '', button('every', 'See all' if not self.all else 'Show fewer')))
            b = v.get('backup') or {}
            away = lambda id, title, sub, pic: row(title, sub, go('to:' + id), icon=pic)
            return out + [heading('Services'), card(*rows), heading('While you play'),
                          card(row('Pause the heavy ones', 'Games get the graphics card to themselves', switch('pause', (v.get('pause') or {}).get('on') is True, idle))),
                          heading('The rest of it'), card(
                              away('folders', 'Folders and people', 'What\'s shared, and with whom', 'user'),
                              away('drives', 'Drives and backups', 'Backing up now' if b.get('running') else 'Backed up %s' % ago(b['last']) if b.get('last') else 'No backup yet', 'server'),
                              away('apps', 'Server apps and games', 'Minecraft, Passwords, Home Assistant and more', 'apps'),
                              away('house', 'For the whole house', 'Ad blocker, download cache, and this PC\'s AI', 'net'),
                              away('rules', 'When, and what then', 'Quiet hours, rules, alerts on your phone', 'time'))]

        # -------------------------------------------------------------- folders and people
        def see_folders(self):
            v = hs('status', timeout=40)
            shares, people = v.get('shares') or [], v.get('people') or []
            out = [card(row('Share a folder', 'Shows up on your PCs, phones and TVs', button('share', 'Pick a folder', True), icon='folder')), heading('Shared folders')]
            rows = []
            for s in shares:
                i, who = s['id'], s.get('people') if isinstance(s.get('people'), dict) else {}
                sub = 'Its drive isn\'t plugged in' if not s.get('there') else said(who, s.get('write')) + (' Your own devices only.' if s.get('reach') == 'tailscale' else ' Everyone at home who has a name here.')
                rows.append(row(s['name'], sub, button('who:' + i, 'Close' if self.open_row == i else 'Who may'), switch('share:' + i, s.get('on') is not False), icon='folder'))
                if self.open_row == i:
                    rows.append(row('You', '', choice('write:' + i, ['Look', 'Change'], 1 if s.get('write') else 0)))
                    for q in people:
                        a = who.get(q['name'])
                        rows.append(row(q['name'], '', choice('may:%s:%s' % (i, q['name']), ['Nothing', 'Look', 'Change'], {'read': 1, 'write': 2}.get(a, 0))))
                    rows.append(row('Where from', '', choice('reach:' + i, ['My devices', 'Home network too'], 0 if s.get('reach') == 'tailscale' else 1)))
                    rows.append(row('Stop sharing it', 'The folder and what\'s in it stay', button('unshare:' + i, 'Stop')))
            d = (v.get('settings') or {}).get('dropoff') or {}
            f = maybe(tool('hearth-home-server', 'files'), timeout=40)
            drop = next((u for u in (f.get('dropoff') or {}).get('urls') or []), '')
            rows.append(row('Drop off', 'Anyone with the link can put files in, and not see what\'s there', *([button('drop-link', 'Copy the link')] if drop else []), switch('drop', d.get('on') is True), icon='folder'))
            self.drop = drop
            out.append(card(*rows))
            rows = []
            for q in people:
                n = q['name']
                mine = [s['name'] for s in shares if isinstance(s.get('people'), dict) and s['people'].get(n)]
                sub = (' and '.join([', '.join(mine[:-1]), mine[-1]]) if len(mine) > 1 else mine[0] + ' only' if mine else 'Nothing yet: say what under Who may') + '.' + (' Up to %d GB.' % q['quotaGb'] if q.get('quotaGb') else '')
                rows.append(row(n, sub if q.get('account') else 'Needs a password again on this PC', button('person:' + n, 'Close' if self.open_row == 'p:' + n else 'Options'), icon='user'))
                if self.open_row == 'p:' + n:
                    rows += [row('New password', '', button('pw:' + n, 'Change it')), row('A folder of their own', '', switch('own:' + n, bool(q.get('folder')))), row('Remove them', 'Their files stay', button('bye:' + n, 'Remove'))]
            rows.append(row('Add someone', 'They get their own name and password, only for the server', button('someone', 'Add someone')))
            out += [heading('People'), card(*rows)]
            links = f.get('links') or []
            if links:
                out += [heading('Links you gave out'), card(*[row(l.get('label') or os.path.basename(l.get('path') or '') or 'A file',
                        ('Opened %s.' % ('once' if l.get('count') == 1 else '%d times' % l['count']) if l.get('count') else 'Not opened yet.') + (' It has ended.' if l.get('expired') or l.get('used') else ' Ends %s.' % p.when(l['expires'] / 1000, time.time()) if l.get('expires') else ''),
                        button('copy:' + l['id'], 'Copy', able=bool(l.get('urls')) and not l.get('expired')), button('unlink:' + l['id'], 'Stop it'), icon='net') for l in links])]
            self.links = {l['id']: (l.get('urls') or [''])[0] for l in links}
            return out

        # -------------------------------------------------------------- drives and backups
        def see_drives(self):
            v = hs('status', timeout=40)
            rows, free = [], []
            for d in maybe(tool('hearth-home-server', 'drives'), timeout=60).get('drives') or []:
                sm = d.get('smart') or {}
                health = {'ok': 'Healthy.', 'watch': 'Watch it: %s.' % ', '.join(sm.get('signs') or ['it has some wear']), 'failing': 'It\'s failing. Copy what\'s on it somewhere else now.'}.get(sm.get('level'), 'It doesn\'t say how it is.')
                if d.get('empty'):
                    free.append(d)
                    continue
                n = d['name']
                full = ', %d%% full' % round(100 * d['used'] / d['total']) if d.get('total') else ''
                rows.append(row('Main drive' if d.get('system') else d.get('model') or n, '%s%s. %s' % (d.get('sizeText') or gb(d.get('size') or 0), full, health), button('drive:' + n, 'Close' if self.open_row == n else 'Details'), icon='server'))
                if self.open_row == n:
                    t = sm.get('temp')
                    facts = [d.get('model'), d.get('kind'), 'on USB' if d.get('usb') else '', '%d °F' % round(t * 9 / 5 + 32) if t else '', ', '.join(d.get('fs') or [])]
                    rows.append(row(', '.join(x for x in facts if x), ', '.join(d.get('mounts') or [])))
            if free:
                rows.append(row('Add a drive', 'One is plugged in and isn\'t used yet' if len(free) == 1 else '%d are plugged in and aren\'t used yet' % len(free), button('add-drive', 'Use it', True)))
            out = [card(*(rows or [row('The drives didn\'t answer', 'It looks again in a moment', icon='server')]))]
            jobs = v.get('backups') or []
            rows = []
            for j in jobs:
                i, st, t = j['id'], j.get('state') or {}, j.get('target') or {}
                ok, last = st.get('lastOk'), st.get('last') if isinstance(st.get('last'), dict) else {}
                when = {'hourly': 'Every hour.', 'weekly': 'Once a week.'}.get(j.get('every'), 'Every night at %s.' % clock(j.get('at') or '03:00'))
                sub = 'Backing up now' if st.get('running') else when + (' Last one: %s.' % p.when(ok, time.time()) if ok else ' None has finished yet.') + (' The last try didn\'t work: %s' % last['error'] if last.get('error') else '')
                rows.append(row(j.get('name') or 'A backup', sub, button('back:' + i, 'Close' if self.open_row == i else 'Options'), switch('job:' + i, j.get('on', True) is not False), icon='server'))
                if self.open_row == i:
                    rows += [row('How often', '', choice('often:' + i, ['Every hour', 'Every day', 'Every week'], {'hourly': 0, 'daily': 1, 'weekly': 2}.get(j.get('every')))),
                             row('Back it up now', '', button('now:' + i, 'Back up', able=not st.get('running'))), row('Bring something back', 'A folder as it was on a day you pick', button('bring:' + i, 'Pick a day')),
                             row('Remove this backup', 'What\'s saved already stays where it is', button('drop:' + i, 'Remove'))]
                    if self.pick and self.pick[0] == i:
                        rows += [row(p.when(s['at'], time.time()), ', '.join(os.path.basename(x) for x in s['paths'])[:120], button('from:%d' % k, 'Bring it back')) for k, s in enumerate(self.pick[1])] or [row('Nothing is saved yet', '')]
            busy = any((j.get('state') or {}).get('running') for j in jobs)
            rows += [row('Another backup', 'To a drive, another PC of yours, or the cloud. Locked before it leaves this PC.', button('backup-set', 'Set it up')),
                     row('Back up everything', '' if jobs else 'No backup is set up yet', button('backup', 'Backing up' if busy else 'Back up now', True, bool(jobs) and not busy))]
            s = v.get('settings') or {}
            can = [x for x in v.get('shares') or [] if x.get('snapOk')]
            guard = (v.get('services') or {}).get('guardTripped')
            return out + [heading('Backups'), card(*rows), heading('Undo'), card(
                row('Keep how folders were', 'Every hour for a day, every day for two weeks' if can or not v.get('shares') else 'The drive your shared folders are on can\'t do this', switch('snaps', s.get('snapshots') is True, bool(can))),
                row('Stop a program that ruins files', 'Sharing stopped: many files changed at once. Is that right?' if guard else 'If many files change at once, sharing stops and you\'re told',
                    *([button('guard-ok', 'It was me')] if guard else []), switch('guard', (s.get('guard') or {}).get('on') is True), icon='lock'))]

        # -------------------------------------------------------------- server apps and games
        def see_apps(self):
            v = apps('list')
            self.list = v.get('apps') or []
            have = [a for a in self.list if a.get('installed') or a.get('installing')]
            worlds = {w['id']: w for w in maybe(tool('hearth-server-apps', 'worlds'), timeout=20).get('servers') or []}
            rows = []
            for a in have:
                i = a['id']
                w = (worlds.get(i) or {}).get('backups') or []
                sub = '%s %d%%' % (a.get('step') or 'Getting it', round(a.get('progress') or 0)) if a.get('installing') else a['error'] if a.get('error') else 'It stopped by itself' if a.get('failed') else 'Running' if a.get('running') else 'Starting' if a.get('on') else 'Off'
                if w and not a.get('installing') and isinstance(w[0], dict) and w[0].get('at'):
                    sub += '. World backed up %s.' % ago(w[0]['at'])
                web = next((x.get('url') for x in a.get('addresses') or [] if isinstance(x, dict) and str(x.get('url', '')).startswith('http')), '')
                self.ids[i] = web
                rows.append(row(a['name'], sub, *([button('go:' + i, 'Open', able=a.get('running') is True)] if web else []), *([] if a.get('installing') else [button('app:' + i, 'Close' if self.open_row == i else 'Options'), switch('app-on:' + i, a.get('on') is True)]), icon=self.pic(a)))
                if self.open_row == i:
                    for x in (x for x in a.get('addresses') or [] if isinstance(x, dict)):
                        rows.append(row(x.get('where') or 'Its address', x.get('url') or '', button('addr:%s:%d' % (i, a['addresses'].index(x)), 'Copy')))
                    for o in a.get('opts') or []:
                        names = [str(c.get('label') if isinstance(c, dict) else c) for c in o.get('choices') or []]
                        vals = [c.get('value') if isinstance(c, dict) else c for c in o.get('choices') or []]
                        if names:
                            rows.append(row(o['label'], '', lists('opt:%s:%s' % (i, o['key']), names, vals.index(o['value']) if o['value'] in vals else None)))
                    if a.get('password'):
                        rows.append(row('Its password', 'Set' if a['password'].get('set') else 'None yet', button('app-pw:' + i, 'Change it')))
                    if w or i in worlds:
                        rows.append(row('Back up its world', 'It stops for a moment first', button('world:' + i, 'Back up now')))
                    rows.append(row('Remove it', 'Its worlds and files stay on this PC', button('app-gone:' + i, 'Remove')))
            out = [card(*(rows or [row('None yet', 'Get one below. They run beside everything else, and only when they\'re on.', icon='apps')]))]
            rest = [a for a in self.list if a not in have]
            show = rest if self.all else rest[:4]
            out += [heading('Get another'), card(*[row(a['name'], '%s%s' % (a.get('desc') or '', '. %s' % a['size'] if a.get('size') else ''), button('app-get:' + a['id'], 'Get'), icon=self.pic(a)) for a in show],
                                                 row('All of them', '%d more' % (len(rest) - len(show)) if len(rest) > len(show) else '', button('every', 'Show fewer' if self.all else 'See all', able=self.all or len(rest) > 4)))]
            on = [a for a in have if a.get('on')]
            away = sum(1 for a in on if a.get('reach') == 'tailscale')
            return out + [heading('Who can reach them'), card(
                row('Only your own devices', 'At home and away. Off lets everyone on your home network in too.', switch('mine-only', bool(have) and all(a.get('reach') == 'tailscale' for a in have), bool(have))),
                row('Friends\' game servers', 'Only the people you add, only that game', button('friend', 'Add a friend')))]

        def pic(self, a):
            return 'game' if a['id'] in GAMES else {'vaultwarden': 'lock', 'immich': 'picture', 'navidrome': 'music', 'ntfy': 'phone'}.get(a['id'], 'apps')

        # -------------------------------------------------------------- for the whole house
        def dns(self):
            p_ = os.environ.get('HEARTH_SERVER_DNS_STATUS', '/run/hearth/server-dns/status.json')
            try:
                v = json.loads(p.read(p_) or '{}')
            except ValueError:
                v = {}
            return v if isinstance(v, dict) and time.time() - (v.get('at') or 0) < 120 else maybe([sys.executable, '-I', os.path.join(LIBEXEC, 'hearth-server-dns'), 'status'], timeout=25)

        def see_house(self):
            v = self.dns()
            a, c = v.get('ads') or {}, v.get('cache') or {}
            av, cv = a.get('view') or {}, c.get('view') or {}
            today, till = av.get('today'), a.get('pausedUntil') or 0
            on = a.get('on') is True
            sub = 'Stopped until %s' % p.when(till, time.time()) if on and till > time.time() else '%d%% of what was asked for today was an ad' % today['percent'] if on and today else 'Starting' if on and not a.get('running') else 'On' if on else 'Ads and trackers don\'t load, on every device that uses it'
            dev = [d for d in av.get('devices') or [] if isinstance(d, dict)]
            uses = sum(1 for d in dev if d.get('on'))
            out = [card(row('Ad blocker', sub, *([button('ads-go', 'Block again')] if on and till > time.time() else [button('ads-stop', 'Stop for an hour')] if on else []), switch('ads', on), icon='lock'),
                        row('A site stopped working?', 'Let it through', button('allow', 'Allow a site', able=on)),
                        row('Who uses it', '%s. They go back to normal by themselves when this PC is off.' % many(uses, 'device'), button('users', 'Close' if self.open_row == 'users' else 'Choose', able=on and bool(dev))))]
            if self.open_row == 'users':
                out[0]['card'] += [row(d['name'].replace(' · ', ', '), d.get('state') or '', switch('uses:' + d['id'], d.get('on') is True)) for d in dev]
            on = c.get('on') is True
            size = c.get('sizeGB') or 500
            sizes = sorted({*SIZES, size})
            self.sizes = sizes
            names = c.get('storeNames') or {}
            st = c.get('stores') or {}
            rows = [row('Download cache', 'The second PC gets a game from here, not the internet' if not on or c.get('running') else 'Starting', switch('cache', on), icon='apps'),
                    row('This week', '%s not downloaded again' % gb(cv.get('savedWeek') or 0), button('week', 'Close' if self.open_row == 'week' else 'See each day', able=bool(cv.get('bars'))))]
            if self.open_row == 'week':
                rows += [row(b['day'], '', note(gb(b['saved']) if b.get('saved') else 'Nothing')) for b in cv.get('bars') or []]
            rows += [row('Room for it', '%s used. The oldest leaves first when it\'s full.' % gb(cv.get('used') or 0), lists('room', [gb(n * 1e9) for n in sizes], sizes.index(size))),
                     row('Stores', ', '.join(n for k, n in names.items() if st.get(k) is not False) or 'None', button('stores', 'Close' if self.open_row == 'stores' else 'Choose', able=bool(names)))]
            if self.open_row == 'stores':
                rows += [row(n, '', switch('store:' + k, st.get(k) is not False)) for k, n in names.items()]
            out += [heading('Games downloaded once'), card(*rows)]
            s = (maybe(tool('hearth-home-server', 'status'), timeout=40).get('settings') or {}).get('ai') or {}
            ai = maybe(tool('hearth-link-settings', 'ai-status'), timeout=15)
            share = bool(ai.get('here'))
            while_ = 0 if s.get('pause') else 1 if s.get('small') else 2
            out += [heading('This PC\'s AI for the house'), card(row('Your devices may ask it', 'The AI on this PC answers your other devices' if s.get('on') else 'AI chat is off on this PC: turn it on first', switch('ai', share, s.get('on') is True or share), icon='ai'),
                                                                 row('While you play', '', choice('play', ['Pause it', 'Smaller model', 'Keep going'], while_, s.get('on') is True)))]
            return out

        # -------------------------------------------------------------- when, and what then
        def see_rules(self):
            v = maybe([sys.executable, '-I', os.path.join(LIBEXEC, 'hearth-server-rules'), 'status'], timeout=20)
            now = v.get('now') or {}
            rows = []
            for q in v.get('quiet') or []:
                sub = '%s to %s, %s. Fans low, big jobs wait.' % (clock(q['from']), clock(q['to']), (q.get('daysText') or 'every day').replace('Every', 'every').replace('–', ' to '))
                rows.append(row(q.get('name') or 'Quiet hours', sub + (' Quiet now.' if now.get('quiet') == q.get('name') else ''), button('hours:' + q['id'], 'Change'), button('no-quiet:' + q['id'], 'Remove'), switch('quiet:' + q['id'], q.get('on') is True), icon='time'))
            if not rows:
                rows.append(row('Quiet hours', 'Fans low and big jobs wait, at times you pick', button('hours:', 'Pick the times'), icon='time'))
            st = hs('status', timeout=40)
            s = st.get('settings') or {}
            pw = s.get('power') or {}
            rows.append(row('Sleep when nobody needs it', 'After an hour. It wakes up when a device asks for it.', switch('sleep', bool(pw.get('sleepIdle')))))
            out = [card(*rows), heading('When this happens, do that')]
            rows = [row(plain(('when ' if not str(r.get('whenText')).startswith('when') else '') + (r.get('whenText') or '')), plain(r.get('doText') or '') + (', paused' if r.get('paused') else ''), button('no-rule:' + r['id'], 'Remove'), switch('rule:' + r['id'], r.get('on') is True)) for r in v.get('rules') or []]
            rows.append(row('Another one', 'Pick what happens, then what to do', button('make', 'Close' if self.open_row == 'make' else 'Make one', True)))
            if self.open_row == 'make':
                rows += [row('When', '', lists('when', [t for _, t in WHENS], self.rule[0])), row('Then', '', lists('then', [t for _, t in WAITS], self.rule[1])), row('', '', button('made', 'Add it', True))]
            out.append(card(*rows))
            n = maybe(tool('hearth-server-apps', 'ntfy'), timeout=20)
            ns, al = n.get('settings') or {}, s.get('alerts') or {}
            ready, on = bool(ns.get('topic')), ns.get('on') is True
            last = n.get('last') if isinstance(n.get('last'), dict) else {}
            self.phone = n.get('url') or ''
            says_ = 'The last one didn\'t get there: %s' % last['error'] if last.get('error') else 'In the free ntfy app, add: %s' % self.phone if on and self.phone else 'With the free ntfy app, also when you\'re away'
            out += [heading('Tell my phone'), card(row('Your phone', says_, *([button('phone-link', 'Copy'), button('phone-try', 'Send a test')] if on and ready else []), switch('phone', on), icon='phone'),
                    *[row(t, '', switch('alert:' + k, al.get('on') is True and al.get(key) is not False, on)) for k, key, t in
                      (('drive', 'smart', 'A drive is failing or full'), ('backup', 'backup', 'A backup didn\'t finish'))], row('A service stopped by itself', '', switch('alert:service', ns.get('apps') is not False, on)))]
            ups = st.get('ups')
            return out + [heading('If the power goes out'), card(row('Battery backup', ('%s. This PC turns itself off in time.' % (ups if isinstance(ups, str) else ups.get('name') or 'Plugged in')) if ups and pw.get('ups') else 'Plugged in, and not used yet' if ups else 'None plugged in',
                          switch('ups', pw.get('ups') is True) if ups else button('again', 'Look for one'), icon='battery'))]

        # -------------------------------------------------------------- what somebody did
        def later(self, go_):
            """Something that takes a while: the page says so, and goes on when it's done."""
            self.busy = 'yes'

            def run():
                try:
                    go_()
                except Fail as e:
                    self.say({'is': 'say', 'text': str(e)})
                self.busy = ''
                self.wake()
            threading.Thread(target=run, daemon=True).start()

        def copy(self, text, what='Copied'):
            self.say({'is': 'copy', 'text': text, 'say': '%s: %s' % (what, text)})

        def row_(self, which):
            self.open_row, self.pick = '' if self.open_row == which else which, None

        def did(self, id, m):
            what, _, which = id.partition(':')
            on = 'on' if m.get('on') else 'off'
            f = getattr(self, 'do_' + what.replace('-', '_'), None)
            if f:
                f(which, m, on)
            else:
                raise Fail('This page doesn\'t know that.')

        def ask(self, id, title, text, ok, **k):
            self.dialog(id, title, text, ok, **k)

        def do_back(self, *_):
            self.view, self.open_row, self.pick, self.all = '', '', None, False

        def do_to(self, which, *_):
            if which in ('folders', 'drives', 'apps', 'house', 'rules'):
                self.view, self.open_row, self.all = which, '', False

        def do_again(self, *_):
            pass

        def do_every(self, *_):
            self.all = not self.all

        def panel(self, *a):
            return says(tool('hearth-home-panel', *a), timeout=300)

        def do_all(self, _, m, on):
            self.later(lambda: self.panel('all', on))

        def do_on(self, which, m, on):
            self.later(lambda: self.panel('set', which, on))

        def do_pause(self, _, m, on):
            self.later(lambda: self.panel('pause', on))

        def do_link(self, *_):
            self.copy(self.first.get('link') or '')

        def do_comes(self, _, m, on):
            self.desk.set('server-screen', WHEN[m['at']])

        def do_screen(self, *_):
            self.say({'is': 'run', 'run': ['brackhorn-server-screen']})

        def service(self, which):
            return next((x for x in self.first.get('services') or [] if x['id'] == which), {})

        def do_get(self, which, *_):
            self.say({'is': 'before', 'page': self.service(which).get('page') or 'hs-services'})

        def do_open(self, which, *_):
            x = self.service(which)
            self.say({'is': 'run', 'run': ['xdg-open', x['open']]} if x.get('open') else {'is': 'before', 'page': x.get('page') or 'hs-services'})

        # folders
        def do_share(self, which, m, on):
            if which:
                hs('share-set', which, 'on', on)
                return
            r = hs('pick-folder', timeout=900)
            path = r.get('path') or r.get('folder') or ''
            if path:
                hs('share-add', path)

        def do_who(self, which, *_):
            self.row_(which)

        def do_write(self, which, m, on):
            hs('share-set', which, 'write', 'on' if m['at'] == 1 else 'off')

        def do_may(self, which, m, on):
            i, _, n = which.partition(':')
            hs('person-access', n, i, ('none', 'read', 'write')[m['at']])

        def do_reach(self, which, m, on):
            hs('share-set', which, 'reach', 'tailscale' if m['at'] == 0 else 'home')

        def do_unshare(self, which, *_):
            hs('share-remove', which)
            self.open_row = ''

        def do_drop(self, which, m, on):
            if which:                                  # (a backup's Remove)
                if not m.get('yes'):
                    return self.ask('drop:' + which, 'Remove this backup?', 'It stops backing up. What\'s saved already stays where it is.', 'Remove it')
                hs('backup-remove', which)
                self.open_row = ''
            else:
                hs('dropoff', on)

        def do_drop_link(self, *_):
            self.copy(self.drop)

        def do_person(self, which, *_):
            self.row_('p:' + which)

        def do_someone(self, which, m, on):
            """Their name first, then their password."""
            if 'text' not in m:
                return self.ask('someone', 'Add someone', 'What are they called?', 'Next', field={'hint': 'A name'})
            if which:
                hs('person-add', which, hand=m['text'])
            else:
                n = m['text'].strip()
                if not n or ':' in n:
                    raise Fail('They need a name.')
                self.ask('someone:' + n, 'A password for %s' % n, 'They type it on their device. It only opens the server.', 'Add them', field={'hint': 'Their password', 'secret': True})

        def do_pw(self, which, m, on):
            if 'text' not in m:
                return self.ask('pw:' + which, 'A new password for %s' % which, 'The old one stops working.', 'Change it', field={'hint': 'Their new password', 'secret': True})
            hs('person-password', which, hand=m['text'])

        def do_own(self, which, m, on):
            hs('person-folder', which, on)

        def do_bye(self, which, m, on):
            if not m.get('yes'):
                return self.ask('bye:' + which, 'Remove %s?' % which, 'They can\'t open anything here any more. Their files stay.', 'Remove them')
            hs('person-remove', which)
            self.open_row = ''

        def do_copy(self, which, *_):
            self.copy(self.links.get(which) or '')

        def do_unlink(self, which, *_):
            hs('link-remove', which)

        # drives
        def do_drive(self, which, *_):
            self.row_(which)

        def do_add_drive(self, *_):
            self.say({'is': 'before', 'page': 'hs-drives'})

        def do_backup_set(self, *_):
            self.say({'is': 'before', 'page': 'hs-backups'})

        def do_job(self, which, m, on):
            hs('backup-set', which, 'on', on)

        def do_often(self, which, m, on):
            hs('backup-set', which, 'every', ('hourly', 'daily', 'weekly')[m['at']])

        def do_now(self, which, *_):
            hs('backup-now', which)

        def do_backup(self, *_):
            self.later(lambda: self.panel('backup'))

        def do_bring(self, which, *_):
            l = hs('backup-snapshots', which, timeout=180).get('snapshots') or []
            def at(t):
                try:
                    return datetime.datetime.fromisoformat(re.sub(r'(\.\d{1,6})\d*', r'\1', str(t)).replace('Z', '+00:00')).timestamp()
                except ValueError:
                    return 0
            self.pick = (which, sorted(({'id': s['id'], 'at': at(s.get('time')), 'paths': s.get('paths') or []} for s in l if s.get('id')), key=lambda s: -s['at'])[:12])

        def do_from(self, which, m, on):
            s = self.pick[1][int(which)]
            if not m.get('yes'):
                return self.ask('from:' + which, 'Bring it back?', 'It comes into a new folder in Home, beside what\'s there now. Nothing is replaced.', 'Bring it back')
            self.later(lambda: [hs('backup-restore', self.pick[0], s['id'], x, timeout=3600) for x in s['paths']] and self.say({'is': 'say', 'text': 'It\'s back, in a new folder in Home.'}))

        def do_snaps(self, _, m, on):
            hs('set', 'snapshots', on)

        def do_guard(self, _, m, on):
            hs('set', 'guardOn', on)

        def do_guard_ok(self, *_):
            hs('guard-reset')

        # apps
        def app(self, which):
            return next((a for a in self.list if a['id'] == which), {})

        def do_app(self, which, *_):
            self.row_(which)

        def do_go(self, which, *_):
            self.say({'is': 'run', 'run': ['xdg-open', self.ids.get(which) or 'http://localhost']})

        def do_addr(self, which, *_):
            i, _, k = which.partition(':')
            x = self.app(i)['addresses'][int(k)]
            self.copy(x.get('url') or '')

        def do_app_get(self, which, m, on):
            a = self.app(which)
            if a.get('eula') is False and not m.get('yes'):
                return self.ask('app-get:' + which, 'Minecraft\'s rules', 'The server only runs when you agree to Mojang\'s license: %s' % a.get('eulaUrl'), 'I agree')
            if a.get('eula') is False:
                apps('set', which, 'eula', 'on')
            apps('install', which)

        def do_app_on(self, which, m, on):
            a = self.app(which)
            if m.get('on') and (a.get('password') or {}).get('required') and not a['password'].get('set'):
                self.say({'is': 'say', 'text': 'It needs a password first: Options, Its password.'})
                self.open_row = which
                return
            apps('set', which, on)

        def do_opt(self, which, m, on):
            i, _, k = which.partition(':')
            c = next(o for o in self.app(i)['opts'] if o['key'] == k)['choices'][m['at']]
            apps('opt', i, k, str(c.get('value') if isinstance(c, dict) else c))

        def do_app_pw(self, which, m, on):
            if 'text' not in m:
                return self.ask('app-pw:' + which, 'A password for %s' % self.app(which).get('name'), 'At least %d letters or numbers.' % ((self.app(which).get('password') or {}).get('min') or 5), 'Use it', field={'hint': 'The password', 'secret': True})
            apps('password', which, hand=m['text'])

        def do_world(self, which, *_):
            self.later(lambda: apps('world-backup', which, timeout=1800))

        def do_app_gone(self, which, m, on):
            if not m.get('yes'):
                return self.ask('app-gone:' + which, 'Remove %s?' % self.app(which).get('name'), 'Its worlds and files stay on this PC, so getting it again goes on where it was.', 'Remove it')
            apps('remove', which)
            self.open_row = ''

        def do_mine_only(self, _, m, on):
            for a in self.list:
                if a.get('installed'):
                    apps('set', a['id'], 'reach', 'tailscale' if m.get('on') else 'home')

        def do_friend(self, *_):
            self.say({'is': 'before', 'page': 'family'})

        # the house
        def do_ads(self, _, m, on):
            self.later(lambda: root('hearth-server-dns', 'ads', on))

        def do_ads_stop(self, *_):
            root('hearth-server-dns', 'ads-pause', '3600')

        def do_ads_go(self, *_):
            root('hearth-server-dns', 'ads-pause', '0')

        def do_allow(self, _, m, on):
            if 'text' not in m:
                return self.ask('allow', 'Let a site through', 'Its address, like example.com.', 'Allow it', field={'hint': 'example.com'})
            d = re.sub(r'^[a-z]+://', '', m['text'].strip().lower()).split('/')[0].removeprefix('www.')
            if not re.fullmatch(r'([a-z0-9-]{1,63}\.)+[a-z]{2,24}', d):
                raise Fail('A site\'s address, like example.com.')
            root('hearth-server-dns', 'allow', d)
            self.say({'is': 'say', 'text': '%s works again. Open it once more.' % d})

        def do_users(self, *_):
            self.row_('users')

        def do_uses(self, which, m, on):
            root('hearth-server-dns', 'device', which, on)

        def do_cache(self, _, m, on):
            self.later(lambda: root('hearth-server-dns', 'cache', on))

        def do_week(self, *_):
            self.row_('week')

        def do_stores(self, *_):
            self.row_('stores')

        def do_store(self, which, m, on):
            root('hearth-server-dns', 'store', which, on)

        def do_room(self, _, m, on):
            c = self.dns().get('cache') or {}
            root('hearth-server-dns', 'cache-place', c.get('dir') or (c.get('view') or {}).get('dir') or '', str(self.sizes[m['at']]))

        def do_ai(self, _, m, on):
            says(tool('hearth-link-settings', 'ai-serve', on), timeout=60)

        def do_play(self, _, m, on):
            hs('set', 'aiPause', 'on' if m['at'] == 0 else 'off')
            hs('set', 'aiSmall', 'on' if m['at'] == 1 else 'off')

        # rules
        def rules(self, *a):
            return root('hearth-server-rules', *a)

        def do_hours(self, which, m, on):
            if 'text' not in m:
                return self.ask('hours:' + which, 'Quiet hours', 'From when to when? Every day.', 'Use them', field={'hint': '10 PM to 7 AM'})
            a, b = between(m['text'])
            if which:
                self.rules('quiet-remove', which)
            v = self.rules('quiet-add', 'Quiet hours', a, b, 'all')
            new = (v.get('quiet') or [{}])[-1].get('id')
            if new:
                self.rules('quiet-set', new, 'on')

        def do_quiet(self, which, m, on):
            self.rules('quiet-set', which, on)

        def do_no_quiet(self, which, *_):
            self.rules('quiet-remove', which)

        def do_sleep(self, _, m, on):
            hs('set', 'sleepIdle', '60' if m.get('on') else '0')
            if m.get('on'):
                hs('set', 'wakeFromAway', 'on')

        def do_rule(self, which, m, on):
            self.rules('rule-set', which, on)

        def do_no_rule(self, which, *_):
            self.rules('rule-remove', which)

        def do_make(self, *_):
            self.row_('make')

        def do_when(self, _, m, on):
            self.rule[0] = m['at']

        def do_then(self, _, m, on):
            self.rule[1] = m['at']

        def do_made(self, *_):
            self.rules('rule-add', WHENS[self.rule[0]][0], WAITS[self.rule[1]][0])
            self.open_row = ''

        # the phone
        def do_phone(self, _, m, on):
            if m.get('on') and not (maybe(tool('hearth-server-apps', 'ntfy')).get('settings') or {}).get('topic'):
                apps('ntfy-set', 'topic', 'new')
            apps('ntfy-set', 'on', on)
            if m.get('on'):
                apps('ntfy-set', 'alerts', 'on')
                hs('set', 'alertsOn', 'on')

        def do_phone_link(self, *_):
            self.copy(self.phone)

        def do_phone_try(self, *_):
            apps('ntfy-test')
            self.say({'is': 'say', 'text': 'Sent. It should be on your phone in a moment.'})

        def do_alert(self, which, m, on):
            if which == 'service':
                apps('ntfy-set', 'apps', on)
                return
            for k in ('alertSmart', 'alertFull') if which == 'drive' else ('alertBackup',):
                hs('set', k, on)
            if m.get('on'):
                hs('set', 'alertsOn', 'on')

        def do_ups(self, _, m, on):
            hs('set', 'ups', on)

    return {'server': Server}
