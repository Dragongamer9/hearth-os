"""More of Settings' pages for hearth-pc-panel: Printers, Apps, Accounts, Time and language, Accessibility, and Privacy and
security. Each only shows what the system's own programs say, and asks them
for changes. `pages(p)` gets the panel itself, for what every page is made of."""
import glob
import hashlib
import json
import os
import re
import sys
import threading
import time
import urllib.request


def pages(p):
    row, card, heading, button, switch, lists, Fail = p.row, p.card, p.heading, p.button, p.switch, p.lists, p.Fail
    tool = lambda name, *a: [sys.executable, os.path.join(p.HERE, name), *a]
    admin = lambda *a: ['pkexec', p.ADMIN, *a]

    def many(n, one, more=None):
        return '%d %s' % (n, one if n == 1 else more or one + 's')

    def size(n):
        return '%d MB' % max(1, round(n / 1e6)) if n < 1e9 else ('%.1f GB' % (n / 1e9)).replace('.0 ', ' ')

    def why(cmd, sorry, **k):
        """Runs it; what went wrong is said in its own words when it has some."""
        code, out, err = p.run(cmd, **k)
        if code:
            last = next((l.strip() for l in reversed((err + '\n' + out).splitlines()) if l.strip()), '')
            if code in (126, 127) or 'dismissed' in last.lower() or 'not authorized' in last.lower():
                raise Fail('That needs an administrator\'s okay, so nothing was changed.')
            last = re.sub(r'^error:\s*', '', last)
            raise Fail(sorry + (' (%s)' % last[:160] if last else ''))
        return out

    # ------------------------------------------------------------------ Printers
    class Printers(p.Page):
        every = 5.0

        def open(self):
            self.found, self.looking, self.options, self.busy = None, False, '', {}
            self.threed, self.threed_at = None, 0.0
            self.names = []

        def look_3d(self):
            """3D printers answer over the network, which can take a while: beside the page."""
            if time.time() - self.threed_at < 15:
                return
            self.threed_at = time.time()

            def go():
                v = p.asked(tool('hearth_printers.py', 'states'), timeout=40)
                l = v.get('printers') or v.get('states')
                self.threed = l if isinstance(l, list) else self.threed or []
                self.wake()
            threading.Thread(target=go, daemon=True).start()

        def blocks(self):
            self.look_3d()
            v = p.asked(tool('hearth-system', 'printers'), timeout=20)
            have = v.get('printers') or []
            here = v.get('cups') is True
            self.names = [x['name'] for x in have]
            out = [card(row('Add a printer', 'Turn it on first. Most are found by themselves, over Wi-Fi or a cable.' if here else 'Printing isn\'t running on this PC right now.',
                            button('look', 'Looking' if self.looking else 'Look for printers', True, here and not self.looking) if here else button('start', 'Start it', True), icon='print'))]
            if self.found is not None:
                new = [(k, d) for k, d in enumerate(self.found) if d.get('uri') not in {x.get('uri') for x in have}]
                rows = [row(d.get('info') or d.get('makeModel') or 'A printer', 'Adding it' if self.busy.get(d['uri']) else d.get('makeModel') or 'Found on your network', button('add:%d' % k, 'Add', able=d['uri'] not in self.busy), icon='print') for k, d in new[:12]]
                out += [heading('Found'), card(*(rows or [row('No new ones', 'Is it on, and on the same network as this PC? Then look again.', icon='print')]))]
            rows = []
            for x in have:
                n = x['name']
                state = {'printing': 'Printing', 'disabled': 'Paused'}.get(x['state'], 'Ready')
                if x.get('reason') and x['state'] != 'printing':
                    state = x['reason']
                first = x.get('default')
                rows.append(row(x.get('info') or n.replace('_', ' '), state + ('. Used when you just press Print.' if first else ''),
                                button('test:' + n, 'Print a test page') if first else button('first:' + n, 'Use this one first'), button('more:' + n, 'Close' if self.options == n else 'Options'), icon='print'))
                if self.options == n:
                    if not first:
                        rows.append(row('Try it', 'One page', button('test:' + n, 'Print a test page')))
                    rows.append(row('Printing', 'What waits stays until it goes on' if x['enabled'] else 'Paused: nothing is printed', button('hold:' + n, 'Pause') if x['enabled'] else button('go:' + n, 'Go on')))
                    if x.get('location'):
                        rows.append(row('Where it is', '', p.note(x['location'])))
                    rows.append(row('Remove this printer', 'It can be added again', button('remove:' + n, 'Remove')))
            out += [heading('Your printers'), card(*(rows or [row('None yet', 'A printer you add shows up here', icon='print')]))]
            jobs = p.asked(tool('hearth-printq', 'jobs'), timeout=15).get('jobs') or [] if here else []
            if jobs:
                said = {x['name']: x.get('info') or x['name'].replace('_', ' ') for x in have}
                state = {'printing': 'Printing', 'held': 'On hold'}
                out += [heading('Waiting to print'), card(*[row(j.get('title') or 'Something', '%s, on %s' % (state.get(j.get('state'), 'Waiting'), said.get(j.get('printer'), j.get('printer'))),
                                                                *([button('cancel:' + j['id'], 'Cancel')] if j.get('mine') else []), icon='doc') for j in jobs[:20]])]
            each = [row(x.get('name') or '3D printer', self.printing(x), button('open3d', 'Open'), icon='cube') for x in self.threed or []]
            return out + [heading('3D printers'), card(*(each or [row('None yet' if self.threed is not None else 'Asking your 3D printers', 'A Flashforge on your network, or any other by its name' if self.threed is not None else '', button('open3d', 'Add one'), icon='cube')]))]

        def printing(self, x):
            at, left = x.get('progress'), x.get('left')
            if x.get('state') in ('printing', 'heating') and at is not None:
                h, m = divmod(int(left or 0) // 60, 60)
                about = '' if not left else ' About %s left.' % (many(round(left / 3600), 'hour') if h else many(max(1, m), 'minute'))
                return 'Printing, %d%%.%s' % (round(at * 100 if at <= 1 else at), about)
            if x.get('kind') == 'chiron':
                return 'This PC can\'t see how it\'s doing'
            t = x.get('stateText') or x.get('error') or 'It doesn\'t answer'
            return t.replace('Hearth', 'Brackhorn')

        def did(self, id, m):
            what, _, n = id.partition(':')
            if what in ('test', 'first', 'more', 'hold', 'go', 'remove') and n not in self.names:
                return
            if what == 'start':
                why(['systemctl', 'start', 'cups.service'], 'Printing didn\'t start.', timeout=60)
            elif what == 'look':
                self.looking = True
                self.wake()
                try:
                    v = json.loads(why(admin('printer-discover'), 'Looking didn\'t work.', timeout=90).strip().splitlines()[-1])
                    self.found = [d for d in v.get('devices') or [] if d.get('uri')]
                except (ValueError, IndexError):
                    raise Fail('Looking didn\'t work. Try again in a moment.')
                finally:
                    self.looking = False
            elif what == 'add':
                d = self.found[int(n)]
                called = re.sub(r'[^A-Za-z0-9_-]+', '_', d.get('info') or d.get('makeModel') or 'Printer').strip('_')[:60] or 'Printer'
                name, k = called, 2
                while name in self.names:
                    name, k = '%s_%d' % (called, k), k + 1
                self.busy[d['uri']] = True
                self.wake()
                try:
                    info = re.sub(r'[^\w .,()/&+-]', '', d.get('info') or d.get('makeModel') or '')[:80].strip()
                    why(admin('printer-add', name, d['uri'], *(['--info', info] if info else [])), 'It wasn\'t added. Some printers need a driver from their maker.', timeout=180)
                    if not self.names:
                        p.run(admin('printer-default', name), timeout=60)
                finally:
                    self.busy.pop(d['uri'], None)
            elif what == 'test':
                why(tool('hearth-system', 'printer-test', n), 'The test page wasn\'t sent.')
                self.say({'is': 'say', 'text': 'A test page is on its way.'})
            elif what == 'first':
                why(admin('printer-default', n), 'That wasn\'t changed.', timeout=60)
            elif what == 'more':
                self.options = '' if self.options == n else n
            elif what == 'hold':
                why(admin('printer-pause', n), 'It wasn\'t paused.', timeout=60)
            elif what == 'go':
                why(admin('printer-resume', n), 'It didn\'t go on.', timeout=60)
            elif what == 'remove':
                self.dialog('remove-yes:' + n, 'Remove %s?' % n.replace('_', ' '), 'What waits to be printed on it is taken away too.', 'Remove')
            elif what == 'remove-yes' and m.get('yes'):
                why(admin('printer-remove', n), 'It wasn\'t removed.', timeout=60)
            elif what == 'cancel':
                why(tool('hearth-printq', 'cancel', n), 'It wasn\'t stopped.')
            elif what == 'open3d':
                self.say({'is': 'before', 'page': 'printers3d'})

    # ------------------------------------------------------------------ Apps
    KINDS = (('browser', 'Web pages'), ('image', 'Pictures'), ('video', 'Movies'), ('music', 'Music'), ('text', 'Text'), ('documents', 'PDF and documents'), ('email', 'Mail'), ('files', 'Folders'))
    PARTS = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'hearth', 'parts')
    PART = '/usr/libexec/hearth/hearth-part'

    class Apps(p.Page):
        every = 8.0
        SHOWN = 8

        def open(self):
            self.apps, self.find, self.all, self.options, self.busy, self.sizes, self.entries = None, '', False, '', {}, {}, {}
            self.look_at = 0.0
            self.kinds = []
            self.starts = []

        def entry(self, path):
            """(name, desktop id, whether it's in the menu) of an app's menu entry."""
            t = p.read(path)
            t = t.split('\n[', 1)[0] if t.startswith('[Desktop Entry]') else t
            f = dict(re.findall(r'^(Name|NoDisplay|Hidden|Type|NotShowIn|OnlyShowIn|Comment|Keywords)=(.*)$', t, re.M))
            shown = f.get('NoDisplay', '').lower() != 'true' and f.get('Hidden', '').lower() != 'true' and f.get('Type', 'Application') == 'Application'
            if 'Brackhorn' in f.get('NotShowIn', '') or (f.get('OnlyShowIn') and 'Brackhorn' not in f['OnlyShowIn']):
                shown = False
            return f, shown

        def look(self):
            """Every app somebody added: from Flathub, the Store, or a .deb; and how many the menu has in all."""
            out = []
            for a in p.asked(tool('hearth-flatpak', 'installed'), timeout=30).get('apps') or []:
                out.append({'id': 'flat:' + a['id'], 'name': a.get('name') or a['id'], 'from': 'from the Store', 'size': self.bytes(a.get('size')), 'about': a['id']})
            try:
                here = sorted(os.listdir(PARTS))
            except OSError:
                here = []
            for i in here:
                d = os.path.join(PARTS, i)
                if d not in self.entries:
                    self.entries[d] = next((x for x, shown in (self.entry(e) for e in self.under(d, '.desktop')) if shown and x.get('Name')), None)
                f = self.entries[d]
                if f:
                    out.append({'id': 'part:' + i, 'name': f['Name'], 'from': 'from the Store', 'size': self.heavy(d), 'about': '%s %s' % (f.get('Comment', ''), f.get('Keywords', ''))})
            for a in p.asked(tool('hearth-debbox', 'list'), timeout=20).get('packages') or []:
                out.append({'id': 'deb:' + a['package'], 'name': (a.get('apps') or [{}])[0].get('name') or a['package'], 'from': 'a .deb you added', 'size': int(a.get('size') or 0), 'about': a['package']})
            names = set()
            for d in (os.environ.get('XDG_DATA_DIRS') or '/usr/local/share:/usr/share').split(':') + [os.path.dirname(os.path.dirname(PARTS))]:
                try:
                    for n in os.listdir(os.path.join(d, 'applications')):
                        if n.endswith('.desktop') and n not in names and self.entry(os.path.join(d, 'applications', n))[1]:
                            names.add(n)
                except OSError:
                    pass
            self.count = max(len(names), len(out))
            return sorted(out, key=lambda a: (-a['size'], a['name'].lower()))

        def under(self, d, end):
            for at, dirs, files in os.walk(d):
                dirs[:] = [x for x in dirs if x not in ('node_modules', '.git')][:40]
                for f in files:
                    if f.endswith(end):
                        yield os.path.join(at, f)

        def heavy(self, d):
            if d not in self.sizes:
                code, out, _ = p.run(['du', '-sbx', d], timeout=60)
                self.sizes[d] = int(out.split()[0]) if code == 0 and out.split() and out.split()[0].isdigit() else 0
            return self.sizes[d]

        def bytes(self, t):
            m = re.match(r'^\s*([\d.]+)\s*([kKMGT]?)i?B?', str(t or '').replace('\xa0', ' ').replace(',', '.'))
            return int(float(m.group(1)) * {'': 1, 'k': 1e3, 'K': 1e3, 'M': 1e6, 'G': 1e9, 'T': 1e12}[m.group(2)]) if m else 0

        def blocks(self):
            if self.apps is None or time.time() - self.look_at > 30:
                self.apps, self.look_at = self.look(), time.time()
                self.kinds = [k for k in p.asked(tool('hearth-system', 'defaults'), timeout=30).get('kinds') or [] if k.get('kind') in dict(KINDS) and k.get('options')]
                self.starts = p.asked(tool('hearth-tasks', 'startup'), timeout=30).get('items') or []
            total = sum(a['size'] for a in self.apps)
            q = self.find.lower().split()
            shown = [a for a in self.apps if all(w in (a['name'] + ' ' + a['about']).lower() for w in q)]
            out = [card(row('Your apps', many(self.count, 'app') + (', %s added by you' % size(total) if total else ''), button('store', 'Open the Store'), icon='apps'),
                        row('Find an app', '%s fit "%s"' % (len(shown) or 'None', self.find) if q else 'By name, or by what it\'s for', *([button('all-again', 'Show all')] if q else []), button('find', 'Search')))]
            rows = []
            some = shown if self.all or q else shown[:self.SHOWN]
            for a in some:
                i = a['id']
                idle = i not in self.busy
                rows.append(row(a['name'], self.busy.get(i) or (size(a['size']) + ', ' if a['size'] else '') + (a['from'] if a['size'] else a['from'][0].upper() + a['from'][1:]),
                                button('more:' + i, 'Close' if self.options == i else 'Options', able=idle), button('remove:' + i, 'Remove', able=idle), icon=self.icon(a)))
                if self.options == i:
                    if i.startswith('flat:'):
                        rows.append(row('What it may use', 'Your files, the camera, the internet', button('may:' + i, 'Look')))
                    rows.append(row('In the Store', 'What it is, and what\'s new', button('see:' + i, 'See it')))
            if len(shown) > len(some):
                rows.append(row('And %d more' % (len(shown) - len(some)), '', button('all', 'Show all')))
            out += [heading('Biggest first'), card(*(rows or [row('Nothing here' if q else 'None added yet', 'Apps you get from the Store show up here', icon='apps')]))]
            names = dict(KINDS)
            each = []
            for k in sorted(self.kinds, key=lambda k: list(names).index(k['kind'])):
                o = [x.get('id') for x in k['options']]
                each.append(row(names[k['kind']], '', lists('opens:' + k['kind'], [x.get('name') or x.get('id') for x in k['options']], o.index(k['current']) if k.get('current') in o else None)))
            if each:
                out += [heading('Which app opens it'), card(*each)]
            s = [row(x.get('name') or 'An app', self.starting(x), switch('starts:%d' % n, x.get('on'), x.get('canChange') is not False)) for n, x in enumerate(self.starts)]
            return out + [heading('When you sign in'), card(*(s or [row('Nothing starts by itself', 'An app that wants to shows up here')]))]

        def starting(self, x):
            if not x.get('on'):
                return 'Doesn\'t start by itself'
            t = x.get('added')
            return 'Starts by itself' + (', takes %s' % ('less than a second' if t < 1 else many(round(t), 'second')) if isinstance(t, (int, float)) else '')

        def icon(self, a):
            t = (a['name'] + ' ' + a['about']).lower()
            return next((i for i, w in (('game', 'steam|game|lutris|heroic|emulat'), ('music', 'music|audio|song|spotify'), ('net', 'browser|discord|chat|mail|web|internet'), ('cube', 'blender|3d|cad'), ('doc', 'office|write|text|note|pdf')) if re.search(w, t)), 'apps')

        def app(self, id):
            return next((a for a in self.apps or [] if a['id'] == id), None)

        def did(self, id, m):
            what, _, i = id.partition(':')
            a = self.app(i)
            if what == 'store':
                self.say({'is': 'run', 'run': [p.STORE]})
            elif what == 'find':
                self.dialog('find-this', 'Find an app', 'Its name, or a word for what it does.', 'Search', {'value': self.find, 'hint': 'Name'})
            elif what == 'find-this' and 'text' in m:
                self.find = m['text'].strip()[:60]
            elif what == 'all-again':
                self.find = ''
            elif what == 'all':
                self.all = True
            elif what == 'more' and a:
                self.options = '' if self.options == i else i
            elif what == 'may' and a:
                self.say({'is': 'before', 'page': 'app-permissions'})
            elif what == 'see' and a:
                self.say({'is': 'run', 'run': [p.STORE, '--app', i.partition(':')[2]]})
            elif what == 'remove' and a:
                self.dialog('remove-yes:' + i, 'Remove %s?' % a['name'], 'What you made with it stays. You can get it again.', 'Remove')
            elif what == 'remove-yes' and m.get('yes') and a:
                kind, _, n = i.partition(':')
                self.busy[i] = 'Removing it'
                self.wake()
                try:
                    why({'flat': tool('hearth-flatpak', 'remove', n), 'part': [PART, 'remove', n], 'deb': tool('hearth-debbox', 'remove', n)}[kind], '%s wasn\'t removed.' % a['name'], timeout=900)
                finally:
                    self.busy.pop(i, None)
                    self.apps = None
            elif what == 'opens':
                k = next((k for k in self.kinds if k['kind'] == i), None)
                if k:
                    why(tool('hearth-system', 'default-set', i, k['options'][m['at']]['id']), 'That wasn\'t changed.')
                    self.look_at = 0.0
            elif what == 'starts':
                x = self.starts[int(i)]
                why(tool('hearth-tasks', 'startup-set', x['id'], 'on' if m['on'] else 'off'), 'That wasn\'t changed.')
                self.look_at = 0.0

    # ------------------------------------------------------------------ Accounts
    NAME = re.compile(r'^[a-z_][a-z0-9_-]{0,31}$')

    class Accounts(p.Page):
        every = 6.0

        def open(self):
            self.wait, self.options, self.busy = {}, '', ''
            self.finger, self.finger_at = {}, 0.0
            self.people = []

        def blocks(self):
            v = p.asked(tool('hearth-system', 'users'), timeout=20)
            self.people = [u for u in v.get('users') or [] if not u.get('player')]
            me = next((u for u in self.people if u.get('me')), None)
            can = bool(v.get('admin'))
            called = lambda u: u.get('fullname') or u.get('full') or u['name']
            if not me:
                return [card(row('Your account couldn\'t be read', 'Nothing was changed.', button('again', 'Try again'), icon='user'))]
            out = [card(row(called(me), 'You. %s' % ('Can change this PC.' if can else 'Can use this PC.'), button('picture', 'Change picture'), button('password', 'Change password'), icon='user'))]
            by_itself = not os.path.exists(NO_AUTOLOGIN)
            if time.time() - self.finger_at > 20:
                self.finger, self.finger_at = p.asked(tool('hearth-fingerprint', 'status'), timeout=12), time.time()
            f = self.finger
            n = len(f.get('fingers') or [])
            view = p.Desk().view()
            sign = [row('Sign in by itself', 'No password when the PC starts' if can else 'An administrator can change this', switch('by-itself', by_itself, can)),
                    row('Fingerprint', self.busy or ('This PC has no reader' if not f.get('reader') else '%s added' % many(n, 'finger') if n else 'None added yet'),
                        *([button('finger-off', 'Forget them')] if n else []), button('finger', 'Add', able=bool(f.get('reader')) and not self.busy))]
            if 'lock_after_sleep' in view:
                sign.append(row('Ask for the password after sleep', '', switch('after-sleep', view['lock_after_sleep'])))
            out += [heading('Signing in'), card(*sign)]
            rows = []
            for u in self.people:
                if u.get('me'):
                    continue
                rows.append(row(called(u), 'Can change this PC' if u.get('admin') else 'Can use this PC', button('more:' + u['name'], 'Close' if self.options == u['name'] else 'Options', able=can), button('remove:' + u['name'], 'Remove', able=can), icon='user'))
                if self.options == u['name']:
                    rows.append(row('May change this PC', 'Install things and change settings for everybody', switch('admin:' + u['name'], u.get('admin'), can)))
                    rows.append(row('Remove with their files', 'Everything in their folder is deleted for good', button('wipe:' + u['name'], 'Remove everything')))
            rows.append(row('Add someone', 'They get their own desktop and files' if can else 'An administrator can add people', button('add', 'Add someone', able=can)))
            out += [heading('Other people'), card(*rows)]
            steam = p.shutil.which('steam') or p.shutil.which('hearth-steam')
            rows = [row('Steam', 'For Game Mode and your friends', button('steam', 'Open') if steam else button('steam-get', 'Get it'), icon='game')]
            if p.shutil.which('tailscale'):
                try:
                    st = json.loads(p.run(['tailscale', 'status', '--json', '--peers=false'], timeout=5)[1]).get('BackendState')
                except ValueError:
                    st = ''
                inside = st in ('Running', 'Stopped', 'Starting')
                rows.append(row('Tailscale', 'Your own network' if inside else 'Your own network. Not signed in.', button('tail-out', 'Sign out') if inside else button('tail-in', 'Sign in'), icon='flag'))
            return out + [heading('Signed in to'), card(*rows)]

        def did(self, id, m):
            what, _, n = id.partition(':')
            if n and not any(u['name'] == n for u in self.people):
                return
            if what == 'picture':
                self.say({'is': 'pick', 'id': 'picture-file', 'title': 'Pick your picture', 'ok': 'Use it', 'kinds': ['*.png', '*.jpg', '*.jpeg']})
            elif what == 'picture-file' and m.get('path'):
                why(tool('hearth-system', 'picture-set', m['path']), 'The picture wasn\'t changed.', timeout=60)
                self.say({'is': 'say', 'text': 'That\'s your picture now. The sign-in shows it too.'})
            elif what == 'password':
                self.dialog('password-old', 'Change your password', 'First the one you have now. Leave it empty when you have none.', 'Next', {'value': '', 'secret': True, 'hint': 'Password now'})
            elif what == 'password-old' and 'text' in m:
                self.wait['old'] = m['text']
                self.dialog('password-new', 'Your new password', 'At least 4 letters or numbers. Longer is safer.', 'Next', {'value': '', 'secret': True, 'hint': 'New password'})
            elif what == 'password-new' and 'text' in m:
                self.wait['new'] = m['text']
                self.dialog('password-same', 'Once more', 'The new password again, so a slip doesn\'t lock you out.', 'Change it', {'value': '', 'secret': True, 'hint': 'New password'})
            elif what == 'password-same' and 'text' in m:
                old, new = self.wait.pop('old', ''), self.wait.pop('new', None)
                if new != m['text']:
                    raise Fail('Those two weren\'t the same, so your password is still the old one.')
                why(admin('password'), 'Your password is still the old one.', input=json.dumps({'old': old, 'new': new}) + '\n', timeout=90)
                self.say({'is': 'say', 'text': 'Your password is changed.'})
            elif m.get('no') and what.startswith(('password', 'add')):
                self.wait.clear()
            elif what == 'by-itself':
                if m['on']:
                    self.dialog('by-itself-yes', 'Sign in by itself?', 'Anybody who turns this PC on is in, with your files and accounts.', 'Turn on')
                else:
                    why(admin('autologin', 'off'), 'That wasn\'t changed.', timeout=60)
            elif what == 'by-itself-yes' and m.get('yes'):
                why(admin('autologin', 'on'), 'That wasn\'t changed.', timeout=60)
            elif what == 'finger':
                self.busy = 'Touch the reader a few times with your right index finger'
                self.wake()
                try:
                    why(tool('hearth-fingerprint', 'enroll', 'right-index-finger'), 'No finger was added.', timeout=120)
                finally:
                    self.busy, self.finger_at = '', 0.0
            elif what == 'finger-off':
                self.dialog('finger-off-yes', 'Forget your fingers?', 'Your password still works, as always.', 'Forget them')
            elif what == 'finger-off-yes' and m.get('yes'):
                why(tool('hearth-fingerprint', 'delete', 'all'), 'They weren\'t forgotten.', timeout=60)
                self.finger_at = 0.0
            elif what == 'after-sleep':
                p.Desk().set('lock-after-sleep', bool(m['on']))
            elif what == 'more':
                self.options = '' if self.options == n else n
            elif what == 'admin':
                why(admin('user-type', n, 'admin' if m['on'] else 'standard'), 'That wasn\'t changed.', timeout=180)
            elif what == 'remove':
                self.dialog('remove-yes:' + n, 'Remove %s?' % n, 'They can\'t sign in any more. Their files stay on this PC.', 'Remove')
            elif what == 'wipe':
                self.dialog('wipe-yes:' + n, 'Remove %s and every file of theirs?' % n, 'Everything in their folder is deleted for good, and can\'t be brought back.', 'Delete everything')
            elif what in ('remove-yes', 'wipe-yes') and m.get('yes'):
                self.options = ''
                why(admin('user-remove', n, 'keep-home' if what == 'remove-yes' else 'delete-home'), '%s wasn\'t removed.' % n, timeout=300)
            elif what == 'add':
                self.dialog('add-name', 'Add someone', 'What\'s their name?', 'Next', {'value': '', 'hint': 'Name'})
            elif what == 'add-name' and 'text' in m:
                full = ' '.join(m['text'].split())[:60]
                short = re.sub(r'[^a-z0-9_-]', '', full.lower().split(' ')[0] if full else '')
                if not NAME.match(short):
                    raise Fail('A name starts with a letter from A to Z. Nobody was added.')
                if any(u['name'] == short for u in self.people):
                    raise Fail('There\'s already somebody called %s here. Try it with a last name\'s letter behind it.' % short)
                self.wait['add'] = (short, full)
                self.dialog('add-password', 'A password for %s' % full, 'At least 4 letters or numbers. They can change it themselves later.', 'Add them', {'value': '', 'secret': True, 'hint': 'Password'})
            elif what == 'add-password' and 'text' in m:
                short, full = self.wait.pop('add')
                why(admin('user-add', short, 'standard'), 'Nobody was added.', input=json.dumps({'password': m['text'], 'fullname': full}) + '\n', timeout=120)
                self.say({'is': 'say', 'text': '%s can sign in now.' % full})
            elif what == 'steam':
                self.say({'is': 'run', 'run': ['steam' if p.shutil.which('steam') else 'hearth-steam']})
            elif what == 'steam-get':
                self.say({'is': 'run', 'run': [p.STORE, '--app', 'steam']})
            elif what == 'tail-out':
                self.dialog('tail-out-yes', 'Sign out of Tailscale?', 'Your other devices can\'t reach this PC through it until you sign in again.', 'Sign out')
            elif what == 'tail-out-yes' and m.get('yes'):
                why(['tailscale', 'logout'], 'You\'re still signed in.', timeout=30)
            elif what == 'tail-in':
                n_ = p.Network(self.say)
                n_.open()
                n_.tail_set(True)

    # ------------------------------------------------------------------ Time and language
    COMMON = {'America/New_York': 'Eastern', 'America/Chicago': 'Central', 'America/Denver': 'Mountain', 'America/Phoenix': 'Arizona', 'America/Los_Angeles': 'Pacific', 'America/Anchorage': 'Alaska', 'Pacific/Honolulu': 'Hawaii'}

    class Time(p.Page):
        every = 5.0

        def open(self):
            self.zones, self.region, self.region_at, self.layouts, self.adding = None, {}, 0.0, None, False
            self.spell = {}

        def zone_name(self, z):
            city = z['city'] or z['zone']
            return '%s (%s)' % (COMMON[z['zone']], city) if z['zone'] in COMMON else '%s, %s (%s)' % (city, z['region'], z['offset'])

        def blocks(self):
            t = p.asked(tool('hearth-system', 'time'), timeout=15)
            if self.zones is None:
                all_ = [z for z in p.asked(tool('hearth-system', 'timezones'), timeout=30).get('zones') or [] if z.get('zone')]
                self.zones = sorted(all_, key=lambda z: (z['zone'] not in COMMON, list(COMMON).index(z['zone']) if z['zone'] in COMMON else 0, z['city']))
            if time.time() - self.region_at > 30:
                self.region, self.region_at = p.asked(tool('hearth-region', 'status'), timeout=20), time.time()
                self.spell = p.asked(tool('hearth-region', 'spell'), timeout=20)
            view = p.Desk().view()
            now = time.localtime()
            h24 = bool((view.get('time') or {}).get('hours_24'))
            clock = lambda h: time.strftime('%H:%M', now) if h else time.strftime('%I:%M %p', now).lstrip('0')
            here = [z['zone'] for z in self.zones]
            out = [row('%s, %s' % (clock(h24), time.strftime('%A, %B %d', now).replace(' 0', ' ')), 'Set by the internet' if t.get('ntp') else 'Not set by the internet: it can drift', switch('ntp', t.get('ntp'), t.get('canNtp') is not False), icon='time'),
                   row('Time zone', '', lists('zone', [self.zone_name(z) for z in self.zones], here.index(t['timezone']) if t.get('timezone') in here else None, bool(here)))]
            if 'time' in view:
                out += [row('Clock', '', p.choice('hours', [clock(False), clock(True)], int(h24))),
                        row('A week starts on', '', p.choice('week', ['Sunday', 'Monday'], int(bool(view['time'].get('monday')))))]
            self.langs = [l for l in self.region.get('locales') or [] if l.get('id') != 'C.UTF-8' and not l.get('missing')]
            ids = [l['id'] for l in self.langs]
            f = self.region.get('formats') or {}
            lang = self.region.get('lang')
            measure = f.get('LC_MEASUREMENT') or lang or ''
            rows = [row('Language', 'Menus and apps, from the next time you sign in', lists('lang', [l['name'] for l in self.langs], ids.index(lang) if lang in ids else None, bool(ids))),
                    row('Measurements', 'Feet, pounds and Fahrenheit, or meters', p.choice('measure', ['American', 'Metric'], 0 if '_US' in measure or not measure or measure.startswith('C') else 1, bool(ids)))]
            on = (self.spell.get('settings') or {}).get('checkerEnabledByDefault')
            have = bool(self.spell.get('dictionaries'))
            rows.append(row('Check spelling', 'In Notepad, and other apps that can' if have else 'No dictionary is on this PC', switch('spell', on is not False and have, have)))
            more = (view.get('input') or {}).get('more') or []
            typing = []
            if self.layouts is None and (more or self.adding):
                self.layouts = p.asked(tool('hearth-system', 'keyboard-layouts'), timeout=20).get('layouts') or []
            said = {(l['layout'] + ' ' + l.get('variant', '')).strip(): l['name'] for l in self.layouts or []}
            self.more = more
            first = 'Alt and Shift goes to the next one' if more else 'None yet'
            typing.append(row('Other languages to type in', first, button('add', 'Close' if self.adding else 'Add one', able=len(more) < 3 and 'input' in view)))
            if self.adding:
                self.can = [k for k in said if k not in more]
                typing.append(row('Which one', '', lists('layout', [said[k] for k in self.can], None)))
            typing += [row(said.get(k, k), '', button('drop:%d' % n, 'Remove')) for n, k in enumerate(more)]
            typing.append(self.talking())
            return [card(*out), heading('Language'), card(*rows), heading('Typing'), card(*typing)]

        def talking(self):
            """Type by talking: whisper.cpp comes with the system, its voice file is got once, when somebody wants it."""
            got = VOICE_GETS
            if not (p.shutil.which('whisper-cli') or os.path.isfile(os.path.join(LISTEN, 'bin', 'whisper-cli'))):
                return row('Type by talking', 'The part that turns talking into words isn\'t on this PC')
            if any(os.path.isfile(os.path.join(LISTEN, 'models', 'ggml-%s.bin' % v)) for v in VOICES):
                return row('Type by talking', 'Runs on this PC, nothing is sent away', p.note('Super + H'))
            if got.get('at') is not None:
                return row('Type by talking', 'Getting its voice: %d of 142 MB' % (got['at'] / 1048576), button('talk-stop', 'Stop'))
            return row('Type by talking', got.get('wrong') or 'It needs a voice file once, 142 MB. Then it runs on this PC, and nothing is sent away.', button('talk-get', 'Get it'))

        def get_voice(self):
            VOICE_GETS.update(at=0, wrong='', stop=False)
            part = os.path.join(LISTEN, 'models', '.ggml-base.bin.part')

            def go():
                try:
                    os.makedirs(os.path.dirname(part), exist_ok=True)
                    said = hashlib.sha1()
                    with urllib.request.urlopen(VOICE_URL, timeout=30) as r, open(part, 'wb') as f:
                        while True:
                            b = r.read(1 << 18)
                            if not b or VOICE_GETS['stop']:
                                break
                            f.write(b)
                            said.update(b)
                            VOICE_GETS['at'] += len(b)
                    if not VOICE_GETS['stop']:
                        if said.hexdigest() != VOICE_SHA1:
                            raise ValueError('what came isn\'t the file it should be')
                        os.replace(part, os.path.join(os.path.dirname(part), 'ggml-base.bin'))
                except (OSError, ValueError) as e:
                    VOICE_GETS['wrong'] = 'It didn\'t come: %s. Is this PC online?' % str(getattr(e, 'reason', e)).rstrip('.')
                finally:
                    VOICE_GETS['at'] = None
                    try:
                        os.unlink(part)
                    except OSError:
                        pass
                    self.wake()
            threading.Thread(target=go, daemon=True).start()

        def formats(self, lang, measure):
            """What every format goes by: as now, with these two."""
            f = {k: v for k, v in (self.region.get('formats') or {}).items() if k != 'LC_MEASUREMENT'}
            return ['LANG=' + lang] + ['%s=%s' % kv for kv in sorted(f.items())] + (['LC_MEASUREMENT=' + measure] if measure else [])

        def did(self, id, m):
            what, _, n = id.partition(':')
            if what == 'ntp':
                why(admin('ntp', 'on' if m['on'] else 'off'), 'That wasn\'t changed.', timeout=60)
            elif what == 'zone':
                why(admin('timezone', self.zones[m['at']]['zone']), 'The time zone wasn\'t changed.', timeout=60)
                time.tzset()
            elif what == 'hours':
                p.Desk().set('hours-24', m['at'] == 1)
            elif what == 'week':
                p.Desk().set('week-monday', m['at'] == 1)
            elif what in ('lang', 'measure'):
                now = self.region.get('lang') or 'en_US.UTF-8'
                f = (self.region.get('formats') or {}).get('LC_MEASUREMENT', '')
                if what == 'lang':
                    now = self.langs[m['at']]['id']
                else:
                    ids = [l['id'] for l in self.langs]
                    f = next((i for i in ids if '_US' in i), '') if m['at'] == 0 else next((i for i in ids if i.startswith('en_') and '_US' not in i), None) or next((i for i in ids if '_US' not in i), '')
                    if not f:
                        raise Fail('This PC doesn\'t have a language that measures that way.')
                why(admin('locale', *self.formats(now, f)), 'That wasn\'t changed.', timeout=120)
                self.region_at = 0.0
                self.say({'is': 'say', 'text': 'It\'s used from the next time you sign in.'})
            elif what == 'spell':
                why(tool('hearth-region', 'spell-set'), 'That wasn\'t changed.', input=json.dumps({'checkerEnabledByDefault': bool(m['on']), 'backgroundCheckerEnabled': bool(m['on'])}) + '\n')
                self.region_at = 0.0
            elif what == 'add':
                self.adding = not self.adding
            elif what == 'layout':
                p.Desk().set('more-layouts', self.more + [self.can[m['at']]])
                self.adding = False
            elif id == 'talk-get':
                if VOICE_GETS.get('at') is None:
                    self.get_voice()
            elif id == 'talk-stop':
                VOICE_GETS['stop'] = True
            elif what == 'drop':
                p.Desk().set('more-layouts', [k for i, k in enumerate(self.more) if i != int(n)])

    # ------------------------------------------------------------------ Accessibility
    class Access(p.Page):
        every = 4.0

        def set_here(self, **k):
            """What hearth-access does on this desktop: other programs' text and contrast, the sound, the reader."""
            out = why(['env', 'HEARTH_DESKTOP_PID=1'] + tool('hearth-access', 'set', json.dumps(k)), 'That wasn\'t changed.', timeout=60)
            try:
                wrong = json.loads(out.strip().splitlines()[-1]).get('problems') or {}
            except (ValueError, IndexError):
                wrong = {}
            bad = next((str(v) for n, v in wrong.items() if n in k), '')
            if bad:
                raise Fail(bad.rstrip('.') + '.')

        def blocks(self):
            view = p.Desk().view()
            a = view.get('access') or {}
            s = p.asked(['env', 'HEARTH_DESKTOP_PID=1'] + tool('hearth-access', 'status'), timeout=20)
            can, mine = s.get('available') or {}, s.get('settings') or {}
            desk = bool(a)
            text = a.get('text', 100)
            see = [row('Bigger text', 'Only the text, everywhere', p.slider('text', (text - 100) / 30, '%d%%' % text, desk), icon='doc'),
                   row('Zoom in', 'Super and plus. Super and minus goes back.', switch('zoom', a.get('zoom'), desk)),
                   row('Stronger contrast', 'Clear lines around everything', switch('contrast', a.get('contrast'), desk)),
                   row('Colors I can\'t tell apart', 'They move to where you can. Pictures you take keep their own.' if a.get('colors', 'none') != 'none' else '',
                       lists('colors', [n for _, n in COLORS], next((i for i, c in enumerate(COLORS) if c[0] == a.get('colors')), 0), desk and 'colors' in a))]
            said = p.shutil.which('hearth-listen-app') or p.shutil.which('hearth-listen')
            hear = [row('Flash the screen for sounds', 'When something calls you: a message, a bell, a warning', switch('flash', a.get('flash'), desk and 'flash' in a)),
                    row('Same sound in both ears', '', switch('mono', mine.get('monoAudio'))),
                    row('Words for what is said', 'Live, in any app. Runs on this PC.', button('captions', 'Open Listen') if said else button('captions-get', 'Get Listen'))]
            hands = [row('One key at a time', 'Press Shift, let go, then the letter', switch('one-key', a.get('one_key'), desk)),
                     row('Keyboard on the screen', 'Comes up when you tap where text goes. Windows key, Ctrl and O too.', button('keyboard-now', 'Put it away' if a.get('keyboard') else 'Show it', able=desk), switch('keyboard', a.get('keyboard_by_itself'), desk and 'keyboard_by_itself' in a)),
                     row('Read the screen out loud', '' if can.get('orca') else 'The reader isn\'t on this PC', switch('reader', s.get('orcaRunning'), bool(can.get('orca'))))]
            return [card(*see), heading('Hearing'), card(*hear), heading('Hands'), card(*hands)]

        def did(self, id, m):
            if id == 'text':
                if m.get('last', True):
                    to = 100 + round(m['at'] * 6) * 5
                    p.Desk().set('text-size', to)
                    self.set_here(textScale=to / 100)
            elif id == 'contrast':
                p.Desk().set('contrast', bool(m['on']))
                self.set_here(highContrast=bool(m['on']))
            elif id in ('zoom', 'one-key'):
                p.Desk().set(id, bool(m['on']))
            elif id == 'flash':
                p.Desk().set('flash', bool(m['on']))
            elif id == 'colors':
                p.Desk().set('colors', COLORS[m['at']][0])
            elif id == 'keyboard':
                p.Desk().set('keyboard-by-itself', bool(m['on']))
            elif id == 'keyboard-now':
                p.Desk().set('screen-keyboard', not (p.Desk().view().get('access') or {}).get('keyboard'))
            elif id == 'mono':
                self.set_here(monoAudio=bool(m['on']))
            elif id == 'reader':
                self.set_here(screenReader=bool(m['on']))
            elif id == 'captions':
                self.say({'is': 'run', 'run': [p.shutil.which('hearth-listen-app') or 'hearth-listen']})
            elif id == 'captions-get':
                self.say({'is': 'run', 'run': [p.STORE, '--app', 'hearth-listen']})

    # ------------------------------------------------------------------ Privacy and security
    class Privacy(p.Page):
        every = 5.0

        def open(self):
            self.each, self.wall_at, self.wall, self.busy = False, 0.0, {}, False

        def firewall(self):
            if time.time() - self.wall_at > 12:
                self.wall, self.wall_at = p.asked(['python3', FIREWALL, 'status'], timeout=15), time.time()
            return self.wall

        def mics(self):
            """(is there one, may any be heard) of the microphones."""
            try:
                l = json.loads(p.run(['pactl', '--format=json', 'list', 'sources'], timeout=6)[1])
            except ValueError:
                return [], False
            real = [s for s in l if not s.get('name', '').endswith('.monitor')]
            return [s['name'] for s in real], any(not s.get('mute') for s in real)

        def cameras(self):
            """Whether each camera on USB may be used, as the system has it."""
            out = []
            for d in glob.glob(os.path.join(p.SYS, 'bus/usb/devices/*:*')):
                got = []
                for n in ('bInterfaceClass', 'bInterfaceSubClass', 'authorized'):
                    try:
                        with open(os.path.join(d, n)) as f:
                            got.append(f.read().strip())
                    except OSError:
                        got.append('')
                if got[:2] == ['0e', '01']:
                    out.append(got[2] != '0')
            return out

        def listening(self):
            """Who has the microphone open now."""
            try:
                l = json.loads(p.run(['pactl', '--format=json', 'list', 'source-outputs'], timeout=6)[1])
            except ValueError:
                return []
            names = [(o.get('properties') or {}).get('application.name') or '' for o in l if isinstance(o, dict)]
            return sorted({n for n in names if n and n not in OURS})[:3]

        def blocks(self):
            view = p.Desk().view()
            f = self.firewall()
            on, have = f.get('on') is True, f.get('installed') is not False and bool(f)
            up = p.asked(['hearth-update', 'status', '--json'], timeout=10)
            waiting = bool(up.get('waiting')) if isinstance(up, dict) else False
            by_itself = not os.path.exists(NO_AUTOLOGIN)
            sleep = view.get('lock_after_sleep')
            checks = [('Firewall', on, 'On: nobody gets in unless you let them' if on else 'Off'),
                      ('Signing in', not by_itself, 'Asks who you are when the PC starts' if not by_itself else 'The PC signs in by itself'),
                      ('After sleep', bool(sleep), 'It asks for your password' if sleep else 'It doesn\'t ask for your password'),
                      ('Updates', not waiting, 'Nothing waits for a restart' if not waiting else 'An update waits for a restart')]
            bad = [c for c in checks if not c[1]]
            said = ', '.join(('firewall on', 'asks who you are', 'locks after sleep')) if not bad else '%s to look at' % many(len(bad), 'thing')
            top = [row('This PC is protected' if not bad else 'This PC could be safer', said[0].upper() + said[1:], button('each', 'Close' if self.each else 'See each one'), icon='lock')]
            if self.each:
                top += [row(n, t, p.note('Good' if ok else 'Look at this')) for n, ok, t in checks]
            names, may = self.mics()
            cams = self.cameras()
            seen = 'Apps can see you. Capture cards count too.' if any(cams) else 'Off for everybody, capture cards too'
            by = self.listening() if names and may else []
            use = [row('Camera', seen if cams else 'This PC has none', button('who-camera', 'Who may'), switch('camera', any(cams), bool(cams) and not self.busy)),
                   row('Microphone', ('%s hears you now' % ' and '.join(by) if len(by) == 1 else '%s hear you now' % ', '.join(by) if by else 'Apps can hear you' if may else 'Off: no app hears anything') if names else 'This PC has none', button('who-mic', 'Who may'), switch('mic', may, bool(names))),
                   row('Where I am', 'This PC doesn\'t look for where you are. The weather goes by the place you typed.')]
            wall = row('Firewall', ('Nobody gets in unless you let them' if on else 'Off: any device on your network can knock') if have else 'It isn\'t on this PC', button('who-in', 'Who may come in', able=have), switch('wall', on, have and not self.busy), icon='lock')
            guard = [wall]
            if 'lock_when_away' in view:
                guard.append(row('Lock when I\'m away', 'After the screen goes off', switch('away', view['lock_when_away'])))
            guard.append(row('Forget what I opened', 'Files and copied text', button('forget', 'Forget now')))
            count = p.sio.load_json(COUNT, {}).get('countMe') is True
            return [card(*top), heading('What apps may use'), card(*use), heading('Protection'), card(*guard), heading('What we get'),
                    card(row('Send counts of what\'s used', 'That this PC runs Brackhorn, and which version. No names, no files. Off until you turn it on.', switch('count', count)))]

        def did(self, id, m):
            if id == 'each':
                self.each = not self.each
            elif id in ('who-camera', 'who-mic'):
                self.say({'is': 'before', 'page': 'app-permissions'})
            elif id == 'mic':
                for n in self.mics()[0]:
                    why(['pactl', 'set-source-mute', n, '0' if m['on'] else '1'], 'The microphone wasn\'t changed.')
            elif id == 'camera':
                self.busy = True
                self.wake()
                try:
                    why(admin('camera', 'on' if m['on'] else 'off'), 'The camera wasn\'t changed.', timeout=180)
                finally:
                    self.busy = False
            elif id == 'who-in':
                self.say({'is': 'before', 'page': 'firewall'})
            elif id == 'wall':
                if m['on']:
                    self.wall_do('firewall-on')
                else:
                    self.dialog('wall-off', 'Turn the firewall off?', 'Any device on your network could reach the programs on this PC.', 'Turn off')
            elif id == 'wall-off' and m.get('yes'):
                self.wall_do('firewall-off')
            elif id == 'away':
                p.Desk().set('lock-when-away', bool(m['on']))
            elif id == 'forget':
                self.dialog('forget-yes', 'Forget what you opened?', 'The list of files you opened, and what you copied (what\'s pinned stays). The files themselves aren\'t touched.', 'Forget')
            elif id == 'forget-yes' and m.get('yes'):
                why(tool('hearth_files_extras.py', 'recent-forget', 'all'), 'The list wasn\'t cleared.')
                why(tool('hearth-clipboard', 'clear'), 'What you copied wasn\'t forgotten.')
                self.say({'is': 'say', 'text': 'Forgotten.'})
            elif id == 'count':
                p.sio.merge_json(COUNT, {'countMe': bool(m['on'])})

        def wall_do(self, what):
            self.busy = True
            self.wake()
            try:
                why(admin(what), 'The firewall wasn\'t changed.', timeout=180)
            finally:
                self.busy, self.wall_at = False, 0.0

    return {'printers': Printers, 'apps': Apps, 'accounts': Accounts, 'time': Time, 'access': Access, 'privacy': Privacy}


COLORS = [('none', 'None'), ('green', 'Red and green'), ('red', 'Red and green, and red looks dark'), ('blue', 'Blue and yellow'), ('gray', 'Show everything in gray')]
# Type by talking: whisper.cpp's own voice files, where Listen keeps them too, and how far getting one is.
LISTEN = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'hearth', 'listen')
VOICES = ('base', 'small', 'base.en', 'large-v3-turbo-q5_0', 'large-v3-turbo', 'tiny')
VOICE_URL = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin'
VOICE_SHA1 = '465707469ff3a37a2b9b8d8f89f2f99de7299dac'
VOICE_GETS = {}
# (what looks at the microphone here itself: how loud it is, and the room's noise taken out)
OURS = ('Brackhorn-Microphone-Test', 'pavucontrol', 'PulseAudio Volume Control')
FIREWALL = '/usr/libexec/nimbus/hearth-firewall'
COUNT = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'nimbus', 'desktop.json')
NO_AUTOLOGIN = os.environ.get('HEARTH_PANEL_NO_AUTOLOGIN', '/etc/nimbus/no-autologin')
