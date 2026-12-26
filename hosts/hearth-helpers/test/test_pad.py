"""hearth-pad's rules, Python and Rust in step: every press, stick, tick and message goes to both, and everything that
comes out must be the same, one step at a time.

- The old tests (hosts/linux/test/test_hearth_pad*.py) run again with each Pad they make followed by a Rust one. What a
  test does behind the Pad's back (setting its insides) can't be passed on: that Pad isn't followed from there, and counted.
- Then a few thousand made-up sessions, always the same ones.
Needs CI's own build (HEARTH_PAD_REPLAY)."""
import importlib.machinery
import importlib.util
import json
import os
import random
import shutil
import subprocess
import tempfile
import unittest

from pair import BIN, CRASH_BIN, ROOT, SHELL, Pair

OLD = os.path.join(ROOT, 'hosts', 'linux', 'test')


def load(name, path):
    loader = importlib.machinery.SourceFileLoader(name, path)
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    loader.exec_module(m)
    return m


def tidy(events):
    """What's let go of together has no order (Python keeps those keys in a set)."""
    out, run = [], []
    for e in events + [None]:
        if e and e[0] == 'press' and not e[2]:
            run.append(e)
            continue
        out += sorted(run)
        run = []
        if e:
            out.append(e)
    return out


class Rust:
    """The Rust Pad: give it a step, get what came out."""

    def __init__(self, game=False, owners=None):
        self.home = tempfile.mkdtemp(prefix='hh-pad-')
        run = os.path.join(self.home, 'run', 'hearth')
        os.makedirs(run)
        real = os.environ.get('XDG_RUNTIME_DIR')
        if real:                       # the same games running, its own game-front.json
            os.symlink(os.path.join(real, 'hearth', 'game-running'), os.path.join(run, 'game-running'))
        env = dict(os.environ, HEARTH_PAD_REPLAY='1', XDG_RUNTIME_DIR=os.path.dirname(run), XDG_DATA_HOME=self.home)
        self.p = subprocess.Popen([CRASH_BIN, 'hearth-pad'], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.step({'new': {'game': game, 'list': owners and str(owners.path), 'dirs': owners and owners.dirs and [str(d) for d in owners.dirs]}})

    def step(self, s):
        self.p.stdin.write(json.dumps(s) + '\n')
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise AssertionError('the Rust one stopped at %r' % s)
        return json.loads(line)

    def game_front(self):
        try:
            with open(os.path.join(self.home, 'run', 'hearth', 'game-front.json')) as f:
                return {k: v for k, v in json.load(f).items() if k != 'pid'}
        except FileNotFoundError:
            return None

    def close(self):
        self.p.stdin.close()
        self.p.stdout.close()
        self.p.wait()
        shutil.rmtree(self.home, ignore_errors=True)


COUNT = {'pads': 0, 'steps': 0, 'left': {}}
STEPS = ('button', 'axes', 'tick', 'command')


def followed(hp):
    """hp.Pad, with a Rust one following it."""
    real = hp.Pad

    class Tee:
        def __init__(self, out, seen):
            self.__dict__.update(_out=out, _seen=seen)

        def __getattr__(self, n):
            return getattr(self._out, n)

        def _both(self, name, *a):
            self._seen.append([name, *json.loads(json.dumps(a))])
            return getattr(self._out, name)(*a) if hasattr(self._out, name) else None

        def move(self, dx, dy): return self._both('move', dx, dy)
        def wheel(self, v, h): return self._both('wheel', v, h)
        def press(self, k, d): return self._both('press', k, bool(d))
        def send(self, o): return self._both('send', o)
        def rumble(self, s, ms): return self._both('rumble', s, ms)

    class Followed(real):
        def __init__(self, out, *a, **kw):
            d = self.__dict__
            d.update(_depth=1, _rust=None, _seen=[])
            real.__init__(self, Tee(out, d['_seen']), *a, **kw)
            if type(self) is Followed and not (self.osk_only or self.plasma or self.gnome):
                d['_rust'] = Rust(self.game, self.owners)
                COUNT['pads'] += 1
            d['_depth'] = 0

        def _leave(self, why):
            if self._rust and not self._depth:
                self._rust.close()
                self.__dict__['_rust'] = None
                COUNT['left'][why] = COUNT['left'].get(why, 0) + 1

        def __setattr__(self, k, v):
            self._leave('set ' + k)
            object.__setattr__(self, k, v)

        def _step(self, name, *a, **kw):
            if self._depth or not self._rust:
                return getattr(real, name)(self, *a, **kw)
            self.__dict__['_depth'] = 1
            old, hp.emit = hp.emit, lambda o: self._seen.append(['send', o])
            del self._seen[:]
            try:
                r = getattr(real, name)(self, *a, **kw)
            finally:
                hp.emit = old
                self.__dict__['_depth'] = 0
            if kw:
                self._leave('named arguments')
                return r
            s = {name: a[0] if name == 'command' else list(a)}
            got = self._rust.step(s)
            COUNT['steps'] += 1
            want = {'out': tidy(self._seen), 'grab': self.wants_grab, 'done': self.done, 'owner': self.owner}
            got['out'] = tidy(got['out'])
            if got != want:
                raise AssertionError('Rust differs at %s\nPython %s\nRust   %s' % (json.dumps(s), json.dumps(want), json.dumps(got)))
            return r

        def __del__(self):
            if self.__dict__.get('_rust'):
                self._rust.close()

    for name in STEPS:
        setattr(Followed, name, (lambda n: lambda self, *a, **kw: self._step(n, *a, **kw))(name))
    # Any other thing a test calls on it directly changes it without the Rust one hearing of it.
    for name, f in vars(real).items():
        if callable(f) and not name.startswith('__') and name not in STEPS:
            def direct(self, *a, _n=name, _f=f, **kw):
                self._leave('called ' + _n)
                return _f(self, *a, **kw)
            setattr(Followed, name, direct)
    return Followed


class TheOldTests(unittest.TestCase):
    def test_they_pass_with_the_rust_one_in_step(self):
        bad = []
        ran = 0
        for n in ('test_hearth_pad', 'test_hearth_pad_clicks', 'test_hearth_pad_focus'):
            m = load('old_' + n, os.path.join(OLD, n + '.py'))
            m.hp.Pad = followed(m.hp)
            r = unittest.TestResult()
            unittest.defaultTestLoader.loadTestsFromModule(m).run(r)
            ran += r.testsRun
            bad += ['%s\n%s' % (t, e[-1500:]) for t, e in r.failures + r.errors]
        left = sum(COUNT['left'].values())
        print('::notice title=hearth-pad in step::%d old tests; %d Rust pads followed %d steps; %d were left at some point (%s)' % (
            ran, COUNT['pads'], COUNT['steps'], left, ', '.join('%s: %d' % x for x in sorted(COUNT['left'].items(), key=lambda x: -x[1])[:12])))
        self.assertEqual(bad, [], '\n'.join(bad[:6]))
        self.assertGreater(COUNT['steps'], 300)


class MadeUp(unittest.TestCase):
    """Random sessions (the same every time): nobody thought of these."""
    APPS = ('', 'foot', 'hearth-settings', 'hearth-files', 'hearth-notes', 'hearth-mods', 'skyrimse.exe', 'steam_app_1', 'Hearth-Tasks.desktop', 'org.quickshell')
    WHY = ('', 'menu', 'Firehold', 'block editor', 'window: hearth-settings Hearth Settings', 'window: x Resource Monitor', 'window: hearth-files Files')

    def session(self, hp, seed, folder):
        r = random.Random(seed)
        listed = os.path.join(folder, 'apps.json')
        out = type('Out', (), {n: lambda *a: None for n in ('move', 'wheel', 'press', 'send', 'rumble')})()
        game = r.random() < 0.15
        pad = followed(hp)(out, game=game, owners=None if game else hp.Owners(listed, dirs=[]))
        names = ('a', 'b', 'x', 'y', 'lb', 'rb', 'lt', 'rt', 'view', 'menu', 'guide', 'l3', 'r3', 'up', 'down', 'left', 'right')
        now, down = 100.0, set()
        flag = lambda: r.random() < 0.6
        try:
            for _ in range(160):
                dt = r.choice((0.008, 0.008, 0.02, 0.05, 0.25, 0.9))
                now += dt
                k = r.random()
                if k < 0.55:
                    b = r.choice(names) if r.random() < 0.7 or not down else r.choice(sorted(down))
                    (down.discard if b in down else down.add)(b)
                    pad.button(b, b in down, now)
                elif k < 0.7:
                    pad.axes(*(r.choice((0.0, 0.1, -0.3, 0.62, -1.0, 1.0, r.uniform(-1, 1))) for _ in range(4)))
                elif k < 0.9:
                    c = r.choice(('focus', 'focus', 'keys', 'keys', 'pause', 'locked', 'osk', 'osk', 'mouse', 'speed', 'radial', 'radial', 'padmouse', 'emit', 'key',
                                  'rumble', 'firehold', 'claim', 'release', 'nonsense'))
                    m = {'cmd': c, 'on': flag(), 'now': now}
                    if c == 'focus':
                        m.update(app=r.choice(self.APPS), title=r.choice(('', 'Title', "It's")))
                        if flag():
                            m['fullscreen'] = r.random() < 0.3
                        if flag():
                            m.update(keys=flag(), why=r.choice(self.WHY), ttl=r.choice((None, 0, 1.5, 500, 'x')))
                    elif c == 'keys':
                        m.update(why=r.choice(self.WHY), ttl=r.choice((None, 0, 0.5, 3)))
                    elif c == 'osk':
                        m.update(open=flag(), split=r.random() < 0.3)
                    elif c == 'speed':
                        m['value'] = r.choice((0.1, 1.7, 9, 'x', '2.5', None))
                    elif c == 'radial':
                        m.update(r.choice(({'open': True}, {'open': False}, {'count': r.randint(-1, 30)}, {'levels': flag()}, {'values': flag()}, {'sel': r.randint(-1, 7)})))
                    elif c == 'emit':
                        m.update(text=r.choice(('Hi, "you"~\n', 'é1', '')), mods=r.choice(([], ['ctrl'], ['shift', 'nope'])))
                    elif c == 'key':
                        m.update(key=r.choice(('enter', 'paste', 'bksp', 'nope', 'left')), n=r.choice((0, 1, 3, None)), mods=r.choice(([], ['alt'])))
                    elif c == 'rumble':
                        m.update(strength=r.choice((0.3, 2)), ms=r.choice((20, 5000)))
                    elif c in ('claim', 'release'):
                        m.update(app=r.choice(self.APPS), who=r.choice(('1', '2')))
                    pad.command(m)
                pad.tick(now, min(0.05, dt))
        finally:
            pad._leave('done')

    def test_sessions(self):
        folder = tempfile.mkdtemp(prefix='hh-')
        old = os.environ.get('XDG_RUNTIME_DIR')
        os.environ['XDG_RUNTIME_DIR'] = folder
        try:
            with open(os.path.join(folder, 'apps.json'), 'w') as f:
                json.dump({'apps': [{'id': 'hearth-mods'}, 'io.github.dragongamer9.hearth.logs']}, f)
            hp = load('pad_made_up', os.path.join(SHELL, 'hearth-pad'))
            hp.PAD_LOG = os.path.join(folder, 'pad.log')
            before = COUNT['steps']
            for seed in range(400):
                try:
                    self.session(hp, seed, folder)
                except AssertionError as e:
                    raise AssertionError('session %d: %s' % (seed, e)) from None
            print('::notice title=hearth-pad in step::400 made-up sessions, %d steps, all the same' % (COUNT['steps'] - before))
        finally:
            shutil.rmtree(folder, ignore_errors=True)
            os.environ.pop('XDG_RUNTIME_DIR') if old is None else os.environ.__setitem__('XDG_RUNTIME_DIR', old)


class TheWholeProgram(Pair):
    """Started as Pad.qml starts it, with the simulated controller desktop-test.yml uses."""
    program = 'hearth-pad'
    fuzzy = ((r'"pid": \d+', '"pid": 0'),)

    def play(self, way):
        import time
        home = tempfile.mkdtemp(prefix='hh-')
        sim = os.path.join(home, 'sim')
        env = {'PATH': '/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': home, 'HEARTH_PAD_SIM': sim, 'HEARTH_HELPERS': way, 'HEARTH_HELPERS_BIN': BIN,
               'PYTHONDONTWRITEBYTECODE': '1', 'LANG': 'C.UTF-8'}
        p = subprocess.Popen(['python3', os.path.join(SHELL, 'hearth-pad')], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        try:
            said = [p.stdout.readline()]
            exe = os.path.basename(os.readlink('/proc/%d/exe' % p.pid))

            def pad(**m):
                with open(os.path.join(sim, 'in'), 'a') as f:
                    f.write(json.dumps(m) + '\n')
                time.sleep(0.06)

            def tell(**m):
                p.stdin.write(json.dumps(m) + '\n')
                p.stdin.flush()
                time.sleep(0.06)
            for b in ('a', 'b', 'up', 'rb', 'y', 'menu'):
                pad(b=b, down=True)
                pad(b=b, down=False)
            tell(cmd='focus', app='hearth-mods', title='Mods')
            pad(b='a', down=True)
            pad(b='a', down=False)
            pad(b='guide', down=True)
            pad(b='guide', down=False)
            pad(b='b', down=True)
            pad(b='b', down=False)
            tell(cmd='focus', app='foot', title='')
            pad(b='a', down=True)
            time.sleep(1)
            p.stdin.close()
            said += p.stdout.read().splitlines(True)
            code = p.wait(10)
            with open(os.path.join(sim, 'out.log')) as f:
                pressed = f.read().split('\n')
            with open(os.path.join(home, '.local/share/nimbus/pad.log')) as f:
                log = [l[20:] for l in f.read().replace(home, '~').splitlines()]
            return exe, {'said': [s for s in said if '"used"' not in s], 'pressed': pressed, 'code': code, 'log': log}
        finally:
            p.poll() is None and p.kill()
            p.wait()
            p.stdout.close()
            shutil.rmtree(home, ignore_errors=True)

    def test_the_same_session(self):
        a, python = self.play('python')
        b, rust = self.play('rust')
        self.assertTrue(a.startswith('python'))
        self.assertEqual(b, os.path.basename(BIN))
        self.assertEqual(python, rust)
        self.assertIn('press BTN_LEFT 1', rust['pressed'])

    def test_the_retired_desktops_stay_in_python(self):
        for way in ('--plasma', '--osk', '--gnome', '--cosmic'):
            r = subprocess.run([BIN, 'hearth-pad', way], capture_output=True, text=True)
            self.assertEqual(r.returncode, 2)
            home = tempfile.mkdtemp(prefix='hh-')
            env = {'PATH': '/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': home, 'HEARTH_PAD_SIM': home, 'HEARTH_HELPERS_BIN': BIN, 'PYTHONDONTWRITEBYTECODE': '1'}
            p = subprocess.Popen([os.path.join(SHELL, 'hearth-pad'), way], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            try:
                self.assertIn('ready', p.stdout.readline())
                self.assertIn('python', os.readlink('/proc/%d/exe' % p.pid))
            finally:
                p.stdin.close()
                p.wait(10)
                p.stdout.close()
                shutil.rmtree(home, ignore_errors=True)


if __name__ == '__main__':
    unittest.main()
