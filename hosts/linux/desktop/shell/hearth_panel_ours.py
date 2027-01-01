"""The pages of Settings for what this system adds, for hearth-pc-panel: Game Mode, Remote play and Your devices. Everything on them is asked of
the programs that own it, and a page writes nothing until somebody changes something."""
import json
import os
import re
import sys
import threading
import time

CONF = lambda: os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'nimbus', 'session.conf')
STORES = (('epic', 'Epic'), ('gog', 'GOG'), ('amazon', 'Amazon'), ('ea', 'EA'), ('ubisoft', 'Ubisoft'), ('battlenet', 'Battle.net'), ('xbox', 'Xbox'), ('itch', 'itch.io'),
          ('heroic', 'Heroic'), ('lutris', 'Lutris'), ('emu', 'Emulators'), ('winapps', 'Windows apps'), ('manual', 'The ones you added'))


def pages(p):
    row, card, heading, button, switch, choice, lists, note, Fail = p.row, p.card, p.heading, p.button, p.switch, p.choice, p.lists, p.note, p.Fail
    tool = lambda name, *a: [sys.executable, os.path.join(p.HERE, name), *a]

    def says(cmd, sorry, **k):
        """Asks a program that answers with JSON. What it says went wrong is said as it is."""
        code, out, err = p.run(cmd, **k)
        last = next((l.strip() for l in reversed((out or '').splitlines()) if l.strip()), '')
        if code or last.startswith('error:'):
            why = re.sub(r'^error:\s*', '', last or (err or '').strip().splitlines()[-1] if (last or (err or '').strip()) else '')
            raise Fail(why[:220] or sorry)
        try:
            v = json.loads(last)
        except ValueError:
            raise Fail(sorry)
        return v if isinstance(v, dict) else {}

    def maybe(cmd, **k):
        try:
            return says(cmd, '', **k)
        except Fail:
            return {}

    def ago(ms, now=None):
        s = (now or time.time()) - ms / 1000
        if s < 90:
            return 'a moment ago'
        for n, one in ((3600, 'minute'), (86400, 'hour')):
            if s < n:
                k = max(1, round(s / (n / 60 if one == 'minute' else 3600)))
                return '%d %s%s ago' % (k, one, '' if k == 1 else 's')
        k = int(s // 86400)
        return 'yesterday' if k == 1 else '%d days ago' % k

    def warm(c):
        return '%d °F' % round(c * 9 / 5 + 32)

    def conf(key, default=''):
        m = re.findall(r'^\s*%s=(.*)$' % re.escape(key), p.read(CONF()), re.M)
        return m[-1].strip().strip('"\'') if m else default

    def conf_set(key, value):
        code, _, err = p.run([sys.executable, os.path.join(p.HERE, 'hearth_settings_io.py'), 'conf-set', CONF(), key, value])
        if code:
            raise Fail('That couldn\'t be saved, so nothing was changed.')

    def beside(go, self):
        """Runs it next to the page, which shows what came of it when it's done."""
        def run():
            try:
                go()
            except Fail as e:
                self.say({'is': 'say', 'text': str(e)})
            self.busy.clear()
            self.wake()
        threading.Thread(target=run, daemon=True).start()

    # ------------------------------------------------------------------ Game Mode
    ON_PAD, OVER = ('nothing', 'ask', 'game'), ('off', 'small', 'full')

    class Game(p.Page):
        every = 5.0

        def open(self):
            self.choosing = False

        def sizes(self, v):
            """What the screen can do, and what's picked: [(says, width, height, rate)]."""
            out = [('The screen\'s own', 0, 0, 0)]
            for m in (v.get('screen') or {}).get('modes') or []:
                for r in m.get('rates') or []:
                    out.append(('%d × %d, %g Hz' % (m['w'], m['h'], round(r)), m['w'], m['h'], round(r)))
            at = next((i for i, o in enumerate(out) if (o[1], o[2], o[3]) == (v.get('w') or 0, v.get('h') or 0, round(v.get('r') or 0))), None)
            return out, at

        def limits(self, v):
            have = [0, 30, 40, 60, 90, 120, 144, 165, 240]
            now = v.get('limit') or 0
            return have if now in have else sorted(have + [now])

        def stores(self):
            f = os.path.join(os.path.expanduser('~'), 'homebrew', 'settings', 'decky-hearth-sync', 'settings.json')
            try:
                s = json.loads(p.read(f) or '{}').get('stores')
            except (ValueError, AttributeError):
                s = {}
            return f, s if isinstance(s, dict) else {}

        def blocks(self):
            v = p.asked(tool('hearth-gamemode-display', 'get'))
            here = bool(p.shutil.which('steam'))
            has = v.get('has') or {}
            sizes, at = self.sizes(v)
            limits = self.limits(v)
            pad = conf('HEARTH_ON_CONTROLLER', 'nothing')
            start = conf('NIMBUS_START_MODE', 'game')
            out = [card(
                row('Game Mode', 'Steam on the whole screen, made for a controller' if here else 'Steam isn\'t on this PC yet. The Store has it.',
                    button('go', 'Go to Game Mode', True) if here else button('get', 'Get Steam', True), icon='game'),
                row('When this PC turns on, open', '', choice('start', ['Desktop', 'Game Mode'], {'desktop': 0, 'game': 1, 'steam': 1}.get(start), here)),
                row('When a controller is turned on', 'Only when no game or movie is open', choice('pad', ['Nothing', 'Ask me', 'Game Mode'], ON_PAD.index(pad) if pad in ON_PAD else 0, here)))]
            hdr = (v.get('screen') or {}).get('hdr') is True
            out += [heading('How games run'), card(
                row('Resolution and refresh rate', 'What the screen shows in Game Mode', lists('size', [s[0] for s in sizes], at)),
                row('Most frames a second', 'Fewer is cooler and quieter', lists('limit', ['No limit' if not n else '%d' % n for n in limits], limits.index(v.get('limit') or 0), has.get('limit') is not False)),
                row('HDR', '' if hdr else 'This screen doesn\'t have it', switch('hdr', hdr and v.get('hdr') is True, hdr and has.get('hdr') is not False)),
                row('Show speed and heat over the game', 'Frames, temperatures and memory', choice('over', ['Off', 'Small', 'Full'], OVER.index(conf('HEARTH_GAME_OVERLAY', 'off')) if conf('HEARTH_GAME_OVERLAY', 'off') in OVER else 0)))]
            decky = os.path.isdir(os.path.join(os.path.expanduser('~'), 'homebrew', 'plugins'))
            _, off = self.stores()
            on = [n for k, n in STORES if off.get(k) is not False]
            saves = maybe(tool('hearth-link-settings', 'saves-status'), timeout=30)
            side = [row('Brackhorn in the side menu', 'Your devices, home server, sound and desktop, from a controller' if decky else 'Game Mode sets its side menu up the first time it opens',
                        switch('side', decky and conf('HEARTH_SIDE_MENU', 'on') != 'off', decky)),
                    row('Games from other stores', 'Epic, GOG and your own show up in Steam', button('stores', 'Close' if self.choosing else 'Choose stores', able=decky), switch('others', decky and bool(on), decky))]
            if self.choosing and decky:
                side += [row(n, '', switch('store:' + k, off.get(k) is not False)) for k, n in STORES]
            side.append(row('Saves follow you', 'The same save on all your devices' if saves else 'Your devices aren\'t answering right now', button('saves', 'See them'), switch('follow', saves.get('on') is True, bool(saves))))
            return out + [heading('In Game Mode\'s side menu'), card(*side)]

        def display(self, **what):
            says(tool('hearth-gamemode-display', 'set', json.dumps(what)), 'That couldn\'t be saved, so nothing was changed.')

        def set_stores(self, changes):
            f, now = self.stores()
            if not os.path.isdir(os.path.join(os.path.expanduser('~'), 'homebrew', 'plugins')):
                raise Fail('Game Mode sets its side menu up the first time it opens.')
            os.makedirs(os.path.dirname(f), exist_ok=True)
            code, _, err = p.run([sys.executable, os.path.join(p.HERE, 'hearth_settings_io.py'), 'merge', f, json.dumps({'stores': {**now, **changes}})])
            if code:
                raise Fail('That couldn\'t be saved, so nothing was changed.')

        def did(self, id, m):
            what, _, which = id.partition(':')
            if what == 'go':
                self.dialog('go', 'Go to Game Mode?', 'Apps that are open close first, so save what you\'re working on. Steam button, Power, Switch to Desktop brings you back.', 'Go to Game Mode') if not m.get('yes') else self.say({'is': 'run', 'run': ['nimbus-mode', 'game']})
            elif what == 'get':
                self.say({'is': 'run', 'run': [p.STORE, '--app', 'steam']})
            elif what == 'start':
                conf_set('NIMBUS_START_MODE', ['desktop', 'game'][m['at']])
            elif what == 'pad':
                conf_set('HEARTH_ON_CONTROLLER', ON_PAD[m['at']])
            elif what == 'size':
                _, w, h, r = self.sizes(p.asked(tool('hearth-gamemode-display', 'get')))[0][m['at']]
                self.display(w=w, h=h, r=r)
            elif what == 'limit':
                self.display(limit=self.limits(p.asked(tool('hearth-gamemode-display', 'get')))[m['at']])
            elif what == 'hdr':
                self.display(hdr=bool(m.get('on')))
            elif what == 'over':
                conf_set('HEARTH_GAME_OVERLAY', OVER[m['at']])
            elif what == 'side':
                conf_set('HEARTH_SIDE_MENU', 'on' if m.get('on') else 'off')
            elif what == 'stores':
                self.choosing = not self.choosing
            elif what == 'others':
                self.set_stores({k: bool(m.get('on')) for k, _ in STORES})
            elif what == 'store' and which in dict(STORES):
                self.set_stores({which: bool(m.get('on'))})
            elif what == 'saves':
                self.say({'is': 'before', 'page': 'saves-sync'})
            elif what == 'follow':
                says(tool('hearth-link-settings', 'saves-set', 'on' if m.get('on') else 'off'), 'Your devices didn\'t answer, so nothing was changed.', timeout=60)
            else:
                raise Fail('This page doesn\'t know that.')

    # ------------------------------------------------------------------ Remote play
    class Remote(p.Page):
        every = 4.0

        def open(self):
            self.busy = {}

        def blocks(self):
            v = p.asked(tool('hearth-remote-desktop', 'status'), timeout=30)
            if not v.get('installed'):
                return [card(row('Play this PC\'s games somewhere else', 'The part that sends the picture isn\'t on this PC yet.', button('get', 'Get it', True), icon='cast'))]
            on, idle = v.get('on') is True, not self.busy
            s = v.get('stream') or {}
            top = 'One moment' if self.busy else 'On your phone, TV, laptop or handheld' if not on or v.get('running') else 'It\'s on, but it stopped by itself'
            out = [card(
                row('Play this PC\'s games somewhere else', top, *([button('again', 'Start it again', True, idle)] if on and not v.get('running') else []), switch('on', on, idle), icon='cast'),
                row('Who can connect', '', choice('who', ['My devices', 'Home network too'], 1 if v.get('reach') == 'home' else 0, on and idle)),
                row('Add a device', 'It shows four numbers. Type them here.' if on else 'Turn this on first', button('add', 'Add one', True, on and idle)))]
            rows = []
            for c in v.get('clients') or []:
                now = s.get('on') and c['name'] in (s.get('who'), s.get('device'))
                sub = ''
                if now:
                    tall = s.get('height') or 0
                    bits = ['4K' if tall == 2160 else '%d × %d' % (s['width'], tall) if tall else '', '%d a second' % s['fps'] if s.get('fps') else '']
                    sub = 'Playing now.' + (' %s.' % ', '.join(b for b in bits if b) if any(bits) else '')
                rows.append(row(c['name'], sub, *([button('stop', 'Stop')] if now else []), button('gone:' + c['uuid'], 'Remove'), icon='pc'))
            if s.get('on') and not any(r['sub'] for r in rows):
                rows.insert(0, row(s.get('who') or 'A device', 'Playing now.', button('stop', 'Stop'), icon='pc'))
            out += [heading('Devices that can play'), card(*(rows or [row('None yet', 'Put Moonlight on the other device, pick this PC in it, and press Add one.', icon='pc')]))]
            out += [heading('While somebody plays from away'), card(
                row('Turn this screen off', 'It comes back when they stop', switch('dark', v.get('screenOff') is True)),
                row('Stay awake', 'So it doesn\'t go to sleep in the middle of a game', switch('awake', v.get('keepAwake') is True)))]
            links = maybe(tool('hearth-link-settings', 'status'), timeout=20)
            mine = [d for d in links.get('peers') or [] if d.get('relation') == 'mine' and d.get('kind') != 'phone']
            asleep = [d for d in mine if not d.get('online') and d.get('canWake')]
            sub = '%d found.' % len(mine) if mine else 'None of your other PCs is added yet'
            if asleep:
                sub += ' %s asleep or off and can be woken.' % ('One is' if len(asleep) == 1 else '%d are' % len(asleep))
            return out + [heading('Your other PCs'), card(row('Play your other PCs from here', sub, button('others', 'Open Remote Play'), icon='cast'))]

        def did(self, id, m):
            what, _, which = id.partition(':')
            ask = lambda *a, **k: says(tool('hearth-remote-desktop', *a), 'Remote play didn\'t answer, so nothing was changed.', timeout=90, **k)
            if what in ('on', 'again', 'who'):
                self.busy['on'] = True
                beside(lambda: ask(*{'on': ('set', 'on', 'on' if m.get('on') else 'off'), 'again': ('start',), 'who': ('set', 'reach', 'home' if m.get('at') == 1 else 'tailscale')}[what]), self)
            elif what == 'add':
                if 'text' not in m:
                    self.dialog('add', 'Add a device', 'In Moonlight on the other device, pick this PC. It shows four numbers.', 'Add it', {'hint': 'Four numbers'})
                    return
                code = re.sub(r'\s', '', m['text'])
                if not re.fullmatch(r'\d{4}', code):
                    raise Fail('It\'s the four numbers the other device shows.')
                ask('pin', code)
                self.say({'is': 'say', 'text': 'Added. It can play this PC\'s games now.'})
            elif what == 'gone':
                if not m.get('yes'):
                    self.dialog(id, 'Remove this device?', 'It can\'t play this PC\'s games any more. It can be added again.', 'Remove it')
                else:
                    ask('unpair', which)
            elif what == 'stop':
                ask('stop')
            elif what in ('dark', 'awake'):
                ask('set', 'screenOff' if what == 'dark' else 'keepAwake', 'on' if m.get('on') else 'off')
            elif what == 'others':
                self.say({'is': 'run', 'run': ['hearth-pc-remote-play']})
            elif what == 'get':
                self.say({'is': 'run', 'run': [p.STORE, '--app', 'pc-remote-play']})
            else:
                raise Fail('This page doesn\'t know that.')

    # ------------------------------------------------------------------ Your devices
    class Devices(p.Page):
        every = 6.0

        def open(self):
            self.more, self.busy = '', {}

        def now(self, d, st):
            """What a device is doing, from its own answer."""
            if not d.get('online'):
                seen = d.get('lastSeen') or 0
                return 'Asleep or off%s' % (', last here %s' % ago(seen) if seen else '')
            if not st:
                return 'On'
            bits = []
            play = st.get('playing')
            if isinstance(play, dict) and play.get('title'):
                bits.append('Playing %s' % play['title'])
            g = (st.get('gpu') or {}).get('temp')
            if g:
                bits.append('graphics card at %s' % warm(g))
            b = st.get('battery')
            out = 'On.' + (' %s.' % ', '.join(bits) if bits else '')
            return out + (' Battery %d%%.' % b['percent'] if isinstance(b, dict) and b.get('percent') is not None else '')

        def blocks(self):
            v = maybe(tool('hearth-link-settings', 'status'), timeout=20)
            if not v:
                return [card(row('Your devices aren\'t answering', 'The part of this PC that talks to them isn\'t running.', button('start', 'Start it', True), icon='flag'))]
            me, s = v.get('me') or {}, v.get('settings') or {}
            code = v.get('pairing') or {}
            shown = code.get('code')
            net = maybe(tool('hearth-link-settings', 'net-status'), timeout=15)
            out = [card(
                row(me.get('name') or 'This PC', 'This one. Your other devices can see it.' if s.get('network') else 'This one. Seen on your home network only.', button('name', 'Rename'), switch('net', s.get('network') is True), icon='pc'),
                row('Add a device', 'Type %s on the other one' % shown if shown else 'A PC, phone, tablet or TV. Both show a code to match.', *([button('stop-add', 'Stop')] if shown else [button('join', 'I have a code'), button('add', 'Add one', True)])))]
            answers = {d['id']: d.get('status') or {} for d in maybe(tool('hearth-device-status', 'devices'), timeout=25).get('devices') or [] if d.get('id')}
            rows = []
            for d in v.get('peers') or []:
                i = d['id']
                word = {'family': 'Family\'s. ', 'friend': 'A friend\'s. '}.get(d.get('relation'), '')
                wake = not d.get('online') and d.get('canWake')
                first = [button('wake:' + i, 'Waking it' if i in self.busy else 'Wake it', able=i not in self.busy)] if wake else [button('send:' + i, 'Send a file', able=d.get('online') is True)]
                rows.append(row(d['name'], word + self.now(d, answers.get(i)), *first, button('more:' + i, 'Close' if self.more == i else 'Options'), icon={'handheld': 'game', 'phone': 'phone'}.get(d.get('kind'), 'pc')))
                if self.more == i:
                    rows.append(row('Games it sends start without asking', '', switch('take:' + i, d.get('alwaysAccept') is True)))
                    rows.append(row('Remove it', 'They stop seeing each other. It can be added again.', button('gone:' + i, 'Remove')))
            phone = maybe(tool('hearth-phone', 'state'), timeout=10)
            for d in (phone.get('state') or {}).get('devices') or []:
                if not d.get('paired'):
                    continue
                b, i = d.get('battery') or {}, d['id']
                near = d.get('reachable') is True
                rows.append(row(d['name'], ('On.' + (' Battery %d%%.' % b['charge'] if b.get('charge', -1) >= 0 else '')) if near else 'Not near this PC right now',
                                button('ring:' + i, 'Ring it', able=near), button('more:' + i, 'Close' if self.more == i else 'Options'), icon='phone'))
                if self.more == i:
                    rows.append(row('Remove it', 'They stop seeing each other. It can be added again.', button('phone-gone:' + i, 'Remove')))
            out += [heading('Your devices'), card(*(rows or [row('None yet', 'Add one above. It shows up here on both.', icon='flag')]))]
            saves = maybe(tool('hearth-link-settings', 'saves-status'), timeout=30)
            ai = maybe(tool('hearth-ai-share', 'status'), timeout=20).get('settings') or {}
            files = 2 if s.get('filesReceive') is False else 0 if s.get('filesAsk') else 1
            holder = (saves.get('holder') or {}).get('name')
            last = (saves.get('last') or {}).get('at') if isinstance(saves.get('last'), dict) else None
            bad = [g for g in saves.get('games') or [] if g.get('state') in ('conflict', 'error')]
            kept = ('Kept on %s.' % holder if holder else 'No PC keeps them yet.') + (' %d need%s a look.' % (len(bad), 's' if len(bad) == 1 else '') if bad else ' All the same, %s.' % ago(last) if last and holder else '')
            out += [heading('What they share'), card(
                row('Files', 'They land in Downloads', choice('files', ['Ask me', 'My devices', 'Off'], files), icon='folder'),
                row('Copy here, paste there', '', switch('clip', s.get('clipboard') is True)),
                row('Games', 'Get one from another device instead of downloading it again', switch('games', s.get('copies') is not False)),
                row('Saves', kept if saves.get('on') else 'Each device keeps its own', button('saves', 'See them'), switch('follow', saves.get('on') is True, bool(saves))),
                row('This PC\'s AI', 'Your other devices may ask it', switch('ai', ai.get('on') is True), icon='ai'))]
            return out

        def did(self, id, m):
            what, _, which = id.partition(':')
            on = 'on' if m.get('on') else 'off'
            link = lambda *a, **k: says(tool('hearth-link-settings', *a), 'Your devices didn\'t answer, so nothing was changed.', timeout=k.pop('timeout', 60), **k)
            if what == 'start':
                p.done(['systemctl', '--user', 'start', 'hearth-link.service'], 'It didn\'t start.')
            elif what == 'name':
                if 'text' not in m:
                    now = (link('status').get('me') or {}).get('name') or ''
                    self.dialog('name', 'Rename this PC', 'What your other devices call it.', 'Rename it', {'value': now, 'hint': 'A name'})
                elif not m['text'].strip():
                    raise Fail('It needs a name.')
                else:
                    link('set', 'name', m['text'].strip()[:40])
            elif what == 'net':
                link('net-set', on, timeout=120)
            elif what == 'add':
                link('pair-open')
            elif what == 'stop-add':
                link('pair-close')
            elif what == 'join':
                self.join(m, link)
            elif what == 'wake':
                self.busy[which] = True
                beside(lambda: link('wake', which, timeout=60), self)
            elif what == 'send':
                v = link('files-send', which, timeout=900)
                if not v.get('cancelled'):
                    self.say({'is': 'say', 'text': 'Sent. It\'s in Downloads over there.'})
            elif what == 'more':
                self.more = '' if self.more == which else which
            elif what == 'take':
                link('accept', which, on)
            elif what in ('gone', 'phone-gone'):
                if not m.get('yes'):
                    self.dialog(id, 'Remove this device?', 'They stop seeing each other and sharing things. Nothing on either one is deleted.', 'Remove it')
                elif what == 'gone':
                    link('unpair', which)
                else:
                    says(tool('hearth-phone', 'call', 'unpair'), 'The phone part didn\'t answer.', hand=json.dumps({'id': which}))
            elif what == 'ring':
                says(tool('hearth-phone', 'call', 'ring'), 'The phone didn\'t answer.', hand=json.dumps({'id': which}))
            elif what == 'files':
                link('files-receive', 'off' if m['at'] == 2 else 'on')
                if m['at'] != 2:
                    link('set', 'filesAsk', 'on' if m['at'] == 0 else 'off')
            elif what == 'clip':
                link('set', 'clipboard', on)
            elif what == 'games':
                link('set', 'copies', on)
            elif what == 'saves':
                self.say({'is': 'before', 'page': 'saves-sync'})
            elif what == 'follow':
                link('saves-set', on)
            elif what == 'ai':
                says(tool('hearth-ai-share', 'set', 'on', on), 'The AI part didn\'t answer, so nothing was changed.', timeout=90)
            else:
                raise Fail('This page doesn\'t know that.')

        def join(self, m, link):
            """A code from the other device: six numbers of one that's near, or a longer one from anywhere."""
            if 'text' not in m:
                self.dialog('join', 'Add a device', 'Type the code the other device shows.', 'Add it', {'hint': 'Its code'})
                return
            code = m['text'].strip()
            if re.fullmatch(r'\d{6}', re.sub(r'\s', '', code)):
                near = [d for d in link('status').get('nearby') or [] if d.get('pairing')]
                if len(near) != 1:
                    raise Fail('No device near this one is showing a code.' if not near else 'More than one device is showing a code. Stop it on the others first.')
                args, code = ('join', near[0]['id']), re.sub(r'\s', '', code)
            else:
                args = ('join-code',)
            link(*args, timeout=130, hand=code)

    return {'game': Game, 'remote': Remote, 'devices': Devices}
