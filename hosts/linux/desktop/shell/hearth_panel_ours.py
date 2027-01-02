"""The pages of Settings for what this system adds, for hearth-pc-panel: Game Mode, Remote play, Your devices, Lights and fans, and Help and logs. Everything on them is asked of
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
CRASHES = os.environ.get('HEARTH_CRASHES', '/var/lib/hearth/crashes')
PICTURES = ('fastest', 'balanced', 'best')
FANS = os.environ.get('HEARTH_FANS', '/usr/libexec/nimbus/hearth-fans')
WAYS = ('quiet', 'balanced', 'cool', 'own')
COLORS = (('Orange', '#F7630C'), ('Red', '#FF2A2A'), ('Pink', '#FF3D9A'), ('Purple', '#8B3DFF'), ('Blue', '#2A6BFF'), ('Light blue', '#5EC8FF'), ('Green', '#2FD65B'), ('Yellow', '#FFC83D'), ('White', '#FFFFFF'))
DOES = (('still', 'Stay'), ('breathing', 'Breathe'), ('heat', 'Follow the heat'), ('night', 'Off at night'))
INVITE = 'https://discord.gg/9yw4fz28Sy'


def pages(p):
    row, card, heading, button, switch, choice, lists, slider, Fail = p.row, p.card, p.heading, p.button, p.switch, p.choice, p.lists, p.slider, p.Fail
    tool = lambda name, *a: [sys.executable, os.path.join(p.HERE, name), *a]
    admin = lambda *a: ['pkexec', p.ADMIN, *a]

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
                row('Picture', 'How it looks against how fast it is' if v.get('gpu') == 'nvidia' else 'This graphics card has one way, its fastest',
                    choice('picture', ['Fastest', 'Balanced', 'Best looking'], PICTURES.index(v['picture']) if v.get('picture') in PICTURES and v.get('gpu') == 'nvidia' else 0, v.get('gpu') == 'nvidia')),
                row('Stay awake', 'So it doesn\'t go to sleep in the middle of a game', switch('awake', v.get('keepAwake') is True)))]
            links = maybe(tool('hearth-link-settings', 'status'), timeout=20)
            mine = [d for d in links.get('peers') or [] if d.get('relation') == 'mine' and d.get('kind') != 'phone']
            asleep = [d for d in mine if not d.get('online') and d.get('canWake')]
            sub = '%d found.' % len(mine) if mine else 'None of your other PCs is added yet'
            if asleep:
                sub += ' %s asleep or off and can be woken.' % ('One is' if len(asleep) == 1 else '%d are' % len(asleep))
            d = p.asked(tool('hearth-vnc', 'status'), timeout=20)
            who = d.get('clients') or []
            at = (d.get('addresses') or {}).get('tailscale') or {}
            where = at.get('name') or at.get('dns') or at.get('ip') or ''
            how = ('%s is connected' % (who[0].get('name') or 'Somebody') if len(who) == 1 else '%d are connected' % len(who)) if who else d['error'] if d.get('error') else \
                'Nobody is connected.' + (' In a VNC app, type %s' % where if where else '') if d.get('on') else 'Shows this screen in a VNC app on your other PCs'
            desk = row('Use this desktop from another PC', how, *([button('away', 'End it')] if who else []), *([button('word', 'Password')] if d.get('on') else []), switch('desk', d.get('on') is True, bool(d)))
            return out + [heading('This PC\'s desktop, and your other PCs'), card(desk, row('Play your other PCs from here', sub, button('others', 'Open Remote Play'), icon='cast'))]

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
            elif what == 'picture':
                ask('set', 'picture', PICTURES[m['at']])
            elif what in ('desk', 'word'):
                vnc = lambda *a, **k: says(tool('hearth-vnc', *a), 'It didn\'t answer, so nothing was changed.', timeout=60, **k)
                if 'text' in m:
                    if len(m['text']) < 8:
                        raise Fail('At least 8 letters or numbers.')
                    vnc('password', hand=m['text'])
                    if self.then_on:
                        vnc('set', 'on', 'on')
                elif what == 'word' or (m.get('on') and not p.asked(tool('hearth-vnc', 'status'), timeout=20).get('password')):
                    self.then_on = what == 'desk'
                    self.dialog('word', 'A password for it', 'The other PC asks for it. It\'s kept with this PC\'s saved passwords.', 'Use it', {'hint': 'At least 8 letters or numbers', 'secret': True})
                else:
                    vnc('set', 'on', 'on' if m.get('on') else 'off')
            elif what == 'away':
                says(tool('hearth-vnc', 'disconnect', 'all'), 'It didn\'t answer.')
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
            net = self.later('net', lambda: maybe(tool('hearth-link-settings', 'net-status'), timeout=15)) or {}
            out = [card(
                row(me.get('name') or 'This PC', 'This one. Your other devices can see it.' if s.get('network') else 'This one. Seen on your home network only.', button('name', 'Rename'), switch('net', s.get('network') is True), icon='pc'),
                row('Add a device', 'Type %s on the other one' % shown if shown else 'A PC, phone, tablet or TV. Both show a code to match.', *([button('stop-add', 'Stop')] if shown else [button('join', 'I have a code'), button('add', 'Add one', True)])))]
            # (a device that's asleep doesn't answer, and that takes seconds to be sure of: the page doesn't wait for it)
            answers = {d['id']: d.get('status') or {} for d in (self.later('devices', lambda: maybe(tool('hearth-device-status', 'devices'), timeout=25)) or {}).get('devices') or [] if d.get('id')}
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
            phone = self.later('phone', lambda: maybe(tool('hearth-phone', 'state'), timeout=10)) or {}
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
            asked = self.later('saves', lambda: maybe(tool('hearth-link-settings', 'saves-status'), timeout=30))
            saves, ai = asked or {}, self.later('ai', lambda: maybe(tool('hearth-ai-share', 'status'), timeout=20))
            files = 2 if s.get('filesReceive') is False else 0 if s.get('filesAsk') else 1
            holder = (saves.get('holder') or {}).get('name')
            last = (saves.get('last') or {}).get('at') if isinstance(saves.get('last'), dict) else None
            bad = [g for g in saves.get('games') or [] if g.get('state') in ('conflict', 'error')]
            kept = ('Kept on %s.' % holder if holder else 'No PC keeps them yet.') + (' %d need%s a look.' % (len(bad), 's' if len(bad) == 1 else '') if bad else ' All the same, %s.' % ago(last) if last and holder else '')
            out += [heading('What they share'), card(
                row('Files', 'They land in Downloads', choice('files', ['Ask me', 'My devices', 'Off'], files), icon='folder'),
                row('Copy here, paste there', '', switch('clip', s.get('clipboard') is True)),
                row('Games', 'Get one from another device instead of downloading it again', switch('games', s.get('copies') is not False)),
                row('Saves', kept if saves.get('on') else 'Looking' if asked is None else 'Each device keeps its own', button('saves', 'See them'), switch('follow', saves.get('on') is True, bool(saves))),
                row('This PC\'s AI', 'Your other devices may ask it', switch('ai', ((ai or {}).get('settings') or {}).get('on') is True, ai is not None), icon='ai'))]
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

    # ------------------------------------------------------------------ Lights and fans
    class Lights(p.Page):
        every = 3.0

        def open(self):
            self.drawing, self.light_file = False, os.path.join(os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config'), 'hearth', 'lights.json')

        def fans(self):
            v = p.asked([sys.executable, '-I', FANS, 'status'], timeout=12)
            have, mode = v.get('fans') or [], v.get('mode')
            if not have:
                return [card(row('Fans', 'This PC minds its own fans, and doesn\'t let a program set them', icon='fan'))]
            heat = ', '.join('%s %s' % (n, warm(v[k])) for k, n in (('processor', 'processor'), ('graphics', 'graphics')) if v.get(k) is not None)
            how = 'The PC minds them itself.' if mode not in WAYS else 'Chosen, but it isn\'t running.' if not v.get('running') else 'Full speed from %s, whatever is chosen.' % warm(85)
            first = [row('Fans', (heat[:1].upper() + heat[1:] + '. ' if heat else '') + how, *([button('fan-pc', 'Let the PC do it')] if mode in WAYS else []),
                         choice('fan', ['Quiet', 'Balanced', 'Cool', 'My own'], WAYS.index(mode) if mode in WAYS else None), icon='fan'),
                     row('My own', 'How fast at each temperature', button('draw', 'Close' if self.drawing else 'Set it'))]
            if self.drawing:
                first += [row('At %s' % warm(t), '', slider('own:%d' % i, (n - 30) / 70, '%d%%' % n)) for i, (t, n) in enumerate(zip((40, 50, 60, 70, 80), v.get('own') or []))]
            held = v.get('held') or {}
            each = []
            for f in have:
                h = held.get(f['id'])
                each.append(row(f['name'], '{:,} turns a minute{}'.format(f['turns'], ', held there' if h is not None else ''), *([button('let:' + f['id'], 'Let it follow')] if h is not None else []),
                                slider('hold:' + f['id'], ((h if h is not None else f['percent']) - 30) / 70, '%d%%' % (h if h is not None else f['percent']), mode in WAYS)))
            return [card(*first), heading('Each fan'), card(*each)]

        def look(self):
            try:
                v = json.loads(p.read(self.light_file) or '{}')
            except ValueError:
                v = {}
            v = v if isinstance(v, dict) else {}
            now = next((x for x in v.get('profiles') or [] if isinstance(x, dict) and x.get('id') == v.get('current')), None) or next(iter(v.get('profiles') or []), None) or {'id': 'gaming', 'name': 'Gaming', 'when': 'game'}
            return v, now, now.get('look') or {}

        def blocks(self):
            app = p.shutil.which('hearth-lights-app')
            out = self.fans() + [heading('Lights')]
            if not app:
                out.append(card(row('All the lights', 'Memory, cooler, keyboard, case: Lights sets them. It isn\'t on this PC yet.', button('get-lights', 'Get it', True), icon='sun')))
            else:
                v, _, l = self.look()
                color = str(l.get('colour') or '#FF8A3D').upper()
                names = [n for n, _ in COLORS]
                at = next((i for i, (_, c) in enumerate(COLORS) if c == color), 0 if color == '#FF8A3D' else None)   # (the one it starts with is an orange too)
                bright = l.get('brightness', 80)
                on = not v.get('allOff')
                out.append(card(row('All the lights', 'Memory, cooler, keyboard, case', button('each-light', 'Each one'), lists('color', names, at, on), switch('lights', on), icon='sun'),
                                row('What they do', '', choice('does', [n for _, n in DOES], next((i for i, (k, _) in enumerate(DOES) if k == l.get('effect')), None), on)),
                                row('How bright', '', slider('bright', bright / 100, '%d%%' % bright, on))))
            cooler, keys = p.shutil.which('hearth-cooler-screen-app'), p.shutil.which('hearth-g15-app')
            return out + [heading('More'), card(
                row('Cooler screen', 'Shows the clock and temperatures', button('cooler', 'Choose what it shows' if cooler else 'Get it')),
                row('Gaming keyboard', 'G keys, macros and its little screen', button('keys', 'Open' if keys else 'Get it')))]

        def set_look(self, **what):
            v, now, l = self.look()
            new = {**now, 'look': {**l, **what}}
            old = v.get('profiles') or []
            all_ = [new if x.get('id') == new['id'] else x for x in old] if any(x.get('id') == new['id'] for x in old) else [new, *old]
            self.keep({'profiles': all_, 'current': new['id'], **({'switch': 'no'} if 'switch' not in v else {})})

        def keep(self, changes):
            code, _, _ = p.run([sys.executable, os.path.join(p.HERE, 'hearth_settings_io.py'), 'merge', self.light_file, json.dumps(changes)])
            if code:
                raise Fail('That couldn\'t be saved, so nothing was changed.')
            p.run(['systemctl', '--user', 'start', 'hearth-openrgb.service', 'hearth-lights.service'], timeout=20)

        def fan_set(self, **what):
            says(admin('fans', json.dumps(what)), 'The fans weren\'t changed.', timeout=60)

        def did(self, id, m):
            what, _, which = id.partition(':')
            if what == 'fan':
                self.fan_set(mode=WAYS[m['at']])
            elif what == 'fan-pc':
                self.fan_set(mode='pc')
            elif what == 'draw':
                self.drawing = not self.drawing
            elif what in ('own', 'hold'):
                if not m.get('last', True):
                    return                             # (only where the hand lets go)
                n = round(30 + m['at'] * 70)
                if what == 'hold':
                    self.fan_set(hold={which: n})
                else:
                    own = list(p.asked([sys.executable, '-I', FANS, 'status'], timeout=12).get('own') or [])
                    i = int(which)
                    own = [min(x, n) if k < i else max(x, n) if k > i else n for k, x in enumerate(own)]
                    self.fan_set(own=own, mode='own')
            elif what == 'let':
                self.fan_set(hold={which: None})
            elif what == 'lights':
                self.keep({'allOff': not m.get('on')})
            elif what == 'color':
                self.set_look(colour=COLORS[m['at']][1])
            elif what == 'does':
                self.set_look(effect=DOES[m['at']][0])
            elif what == 'bright':
                if m.get('last', True):
                    self.set_look(brightness=round(m['at'] * 100))
            else:
                app = {'each-light': 'hearth-lights-app', 'get-lights': 'hearth-lights-app', 'cooler': 'hearth-cooler-screen-app', 'keys': 'hearth-g15-app'}.get(what)
                if not app:
                    raise Fail('This page doesn\'t know that.')
                self.say({'is': 'run', 'run': [app] if p.shutil.which(app) else [p.STORE, '--app', {'keys': 'g15'}.get(what, app.removesuffix('-app'))]})

    # ------------------------------------------------------------------ Help and logs
    class Help(p.Page):
        every = 20.0

        def open(self):
            self.busy, self.looked, self.found, self.seen, self.part, self.parts = {}, 0.0, [], False, 0, []
            self.desk, self.before = p.Desk(), None

        def look(self):
            """Goes through what has to work. What's wrong is said; what can't be asked isn't called fine."""
            bad = []
            for scope in ([], ['--user']):
                code, out, _ = p.run(['systemctl'] + scope + ['list-units', '--failed', '--no-legend', '--plain'], timeout=10)
                names = [l.split()[0].removesuffix('.service') for l in out.splitlines() if l.strip()] if code == 0 else []
                bad += ['A part of the system stopped: %s' % n for n in names]
            try:
                s = os.statvfs(os.path.expanduser('~'))
                if s.f_bavail < s.f_blocks * 0.05:
                    bad.append('The drive is almost full')
            except OSError:
                pass
            if p.run(['pactl', 'info'], timeout=8)[0]:
                bad.append('Sound doesn\'t answer')
            code, out, _ = p.run(['nmcli', '-t', 'networking', 'connectivity'], timeout=8)
            if code or out.strip() not in ('full', 'unknown'):
                bad.append('No internet right now')
            v = p.asked([*admin('update-status')], timeout=30)
            self.before = v.get('rollback') if isinstance(v.get('rollback'), dict) else None
            self.waits = bool(v.get('rollbackQueued'))
            self.found, self.looked = bad, time.time()

        def crashes(self):
            out = []
            for l in reversed(p.read(os.path.join(CRASHES, '%d.jsonl' % os.getuid())).splitlines()):
                try:
                    v = json.loads(l)
                    out.append((v.get('APP') or os.path.basename(v.get('COREDUMP_EXE') or v.get('COREDUMP_COMM') or 'A program'), int(v['__REALTIME_TIMESTAMP']) / 1e6))
                except (ValueError, KeyError, TypeError):
                    continue
            return out[:8]

        def log_parts(self):
            if not self.parts:
                _, out, _ = p.run(['hearth-log', 'show', '-n', '6000'], timeout=20)
                n = [m.group(1) for l in out.splitlines() for m in [re.match(r'[^|]*\|[^|]*\|[^|]*\| *([\w.-]+)', l)] if m]
                self.parts = sorted(set(n), key=lambda x: (-n.count(x), x))[:24]
            return ['Everything, by time'] + self.parts

        def blocks(self):
            if not self.looked:
                self.look()
            n = len(self.found)
            top = row('Everything is working' if not n else '1 thing needs a look' if n == 1 else '%d things need a look' % n,
                      'Looked %s: the system\'s parts, the drive, sound, internet' % ago(self.looked * 1000), button('look', 'Look again', able=not self.busy), icon='help')
            out = [card(top, *[row(b, '') for b in self.found])]
            gone = self.crashes()
            said = '%s closed by itself %s' % (gone[0][0], p.when(gone[0][1], time.time())) if gone else 'Nothing closed by itself'
            view = self.desk.view()
            until = view.get('log_more_until') or 0
            wrong = [row('What went wrong lately', said, button('seen', 'Close' if self.seen else 'See it', able=bool(gone)))]
            if self.seen:
                wrong += [row(a, '%s closed by itself' % p.when(t, time.time())) for a, t in gone]
            out += [heading('Something isn\'t right?'), card(
                row('Send a report', 'The logs of what happened, and your words. Never passwords or what\'s in your files.', button('report', 'Sending' if 'report' in self.busy else 'Write one', True, not self.busy)),
                row('Read the logs', 'What each part of this PC said, by time or by part', lists('part', self.log_parts(), self.part), button('read', 'Open')),
                *wrong,
                row('Say more in the logs', 'For when somebody is looking for a problem. Turns itself off after a day.' if until <= time.time() else 'On until %s' % p.when(until, time.time()),
                    switch('more', until > time.time(), 'log_more_until' in view)))]
            b = self.before
            out += [heading('Getting it back'), card(
                row('The version before this one', 'It starts at the next restart. Going back can be taken back in Updates.' if getattr(self, 'waits', False) else
                    '%s, still here. Your files stay as they are.' % b['version'] if b and b.get('version') else 'None is kept yet. The first is kept with the next update.', button('back', 'Go back to it', able=bool(b) and not getattr(self, 'waits', False) and not self.busy)),
                row('Save my settings', 'To a file in Documents. Put it on a USB stick to take it along.', button('bring', 'Bring some back'), button('save', 'Save')),
                row('Make a Brackhorn USB stick', 'To install it, or to mend a PC that won\'t start', button('stick', 'Make one')))]
            return out + [heading('Help'), card(row('Shortcuts', 'Every key there is', button('keys', 'Open')), row('Ask other people', 'The Brackhorn Discord', button('people', 'Open')))]

        def did(self, id, m):
            keep = lambda *a: says(tool('hearth-settings-keep', *a), 'That didn\'t work, so nothing was changed.')
            if id == 'look':
                self.look()
            elif id == 'report':
                if 'text' not in m:
                    self.dialog('report', 'Send a report', 'What happened? The logs go along, to the people who make Brackhorn. Passwords, what you typed and what\'s in your files never do.', 'Send it', {'hint': 'What happened'})
                    return
                self.busy['report'] = True
                beside(lambda: self.send(m['text'].strip()[:500]), self)
            elif id == 'part':
                self.part = m['at']
            elif id == 'read':
                part = self.log_parts()[self.part] if self.part else None
                code, text, err = p.run(['hearth-log', 'show', *([part] if part else []), '-n', '5000'], timeout=40)
                if code or not text.strip():
                    raise Fail('The logs can\'t be read with this account. An administrator\'s can.' if code else 'There\'s nothing in it yet.')
                to = os.path.join(os.environ.get('XDG_RUNTIME_DIR') or '/tmp', 'Brackhorn log%s.txt' % (', ' + part if part else ''))
                fd = os.open(to, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
                with os.fdopen(fd, 'w') as f:
                    f.write(text)
                self.say({'is': 'run', 'run': ['brackhorn-notepad', to]})
            elif id == 'seen':
                self.seen = not self.seen
            elif id == 'more':
                self.desk.set('log-more', bool(m.get('on')))
            elif id == 'back':
                if not m.get('yes'):
                    self.dialog('back', 'Go back to the version before?', 'It\'s used from the next restart. Your files and settings stay as they are.', 'Go back to it')
                    return
                self.busy['back'] = True
                beside(lambda: (p.done(admin('rollback'), 'It didn\'t go back, so nothing was changed.', timeout=300), self.look()), self)
            elif id == 'save':
                v = keep('save')
                self.say({'is': 'say', 'text': 'Saved in Documents: %s' % os.path.basename(v['file'])})
            elif id == 'bring':
                if 'path' not in m and not m.get('yes'):
                    self.say({'is': 'pick', 'id': 'bring', 'title': 'Pick saved settings', 'ok': 'Use it', 'kinds': ['*.tar.gz']})
                elif 'path' in m:
                    v = keep('look', m['path'])
                    self.file = m['path']
                    self.dialog('bring', 'Bring these settings back?', 'Saved on %s%s. What you have now stays beside each one. Sign out and in to see all of them.' % (p.when(v['at'], time.time()), ' from %s' % v['from'] if v['from'] else ''), 'Bring them back')
                else:
                    keep('back', self.file)
                    self.say({'is': 'say', 'text': 'They\'re back. Sign out and in to see all of them.'})
            elif id == 'stick':
                self.say({'is': 'run', 'run': ['hearth-disks', '--usb']})
            elif id == 'keys':
                self.say({'is': 'run', 'run': ['brackhorn-settings', 'shortcuts']})
            elif id == 'people':
                self.say({'is': 'run', 'run': ['xdg-open', INVITE]})
            else:
                raise Fail('This page doesn\'t know that.')

        def send(self, words):
            code, out, err = p.run(['hearth-send-logs', words], timeout=180)
            m = re.search(r'code:\s*(\S+)', out or '')
            if code or not m:
                raise Fail('The report couldn\'t be sent. Is this PC on the internet?')
            self.say({'is': 'say', 'text': 'Sent, thank you. If you ask about it, its code is %s.' % m.group(1)})

    return {'game': Game, 'remote': Remote, 'devices': Devices, 'lights': Lights, 'help': Help}
