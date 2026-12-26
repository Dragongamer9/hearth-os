"""hearth-input's layouts and engine, Python and Rust in step: the old tests (hosts/linux/test/test_hearth_input.py) with a Rust engine
following each Python one, a few hundred made-up sessions, and every layout through `validate` both ways."""
import copy
import json
import os
import random
import subprocess
import tempfile
import unittest

from pair import CRASH_BIN, ROOT, SHELL, Pair
from test_pad import OLD, load

STEPS = ('button', 'set_axes', 'gyro', 'tick', 'release_all', 'start', 'set_prefs')
COUNT = {'engines': 0, 'steps': 0, 'left': {}}


class Rust:
    def __init__(self, layout, prefs):
        self.p = subprocess.Popen([CRASH_BIN, os.path.join(SHELL, 'hearth-input')], env=dict(os.environ, HEARTH_INPUT_REPLAY='1'), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        r = self.step({'new': {'layout': layout, 'prefs': prefs}})
        if 'error' in r:
            raise AssertionError('Rust refuses the layout: ' + r['error'])

    def step(self, s):
        self.p.stdin.write(json.dumps(s) + '\n')
        self.p.stdin.flush()
        line = self.p.stdout.readline()
        if not line:
            raise AssertionError('the Rust one stopped at %r' % s)
        return json.loads(line)

    def close(self):
        self.p.stdin.close()
        self.p.stdout.close()
        self.p.wait()


def followed(hi):
    real = hi.Engine

    class Tee:
        def __init__(self, out, seen):
            self.__dict__.update(_out=out, _seen=seen)

        def __getattr__(self, n):
            return getattr(self._out, n)

        def key(self, c, d):
            self._seen.append(['key', c, bool(d)])
            return self._out.key(c, d)

        def move(self, x, y):
            self._seen.append(['move', x, y])
            return self._out.move(x, y)

        def wheel(self, v, h):
            self._seen.append(['wheel', v, h])
            return self._out.wheel(v, h)

        def osd(self, t):
            self._seen.append(['osd', t])
            return self._out.osd(t)

    class Followed(real):
        def __init__(self, out, layout, prefs=None):
            d = self.__dict__
            d.update(_depth=1, _rust=None, _seen=[])
            real.__init__(self, Tee(out, d['_seen']), layout, prefs)
            d['_rust'] = Rust(hi.dump_layout(layout), self.prefs)
            COUNT['engines'] += 1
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
            del self._seen[:]
            try:
                r = getattr(real, name)(self, *a, **kw)
            finally:
                self.__dict__['_depth'] = 0
            if name == 'set_axes':
                s = {'axes': [a[0], [kw.get(k, 0.0) if i + 1 >= len(a) else a[i + 1] for i, k in enumerate(('lx', 'ly', 'rx', 'ry', 'lt', 'rt'))]]}
            elif name == 'start':
                t = (a[1] if len(a) > 1 else kw.get('triggers')) or {}
                s = {'start': [sorted(a[0] if a else kw.get('held_buttons', ())), t.get('lt', 0.0), t.get('rt', 0.0)]}
            else:
                assert not kw, kw
                s = {name: list(a) if name in ('button', 'gyro', 'tick') else a[0] if a else True}
            got = self._rust.step(s)
            COUNT['steps'] += 1
            want = {'out': self._seen, 'gyro': self.gyro_active}
            if got != want:
                raise AssertionError('Rust differs at %s\nPython %s\nRust   %s' % (json.dumps(s), json.dumps(want), json.dumps(got)))
            return r

        def __del__(self):
            if self.__dict__.get('_rust'):
                self._rust.close()

    for n in STEPS:
        setattr(Followed, n, (lambda n: lambda self, *a, **kw: self._step(n, *a, **kw))(n))
    return Followed


class TheOldTests(unittest.TestCase):
    def test_they_pass_with_the_rust_one_in_step(self):
        m = load('old_input', os.path.join(OLD, 'test_hearth_input.py'))
        m.hi.Engine = followed(m.hi)
        r = unittest.TestResult()
        unittest.defaultTestLoader.loadTestsFromModule(m).run(r)
        print('::notice title=hearth-input in step::%d old tests; %d Rust engines followed %d steps; left: %s' % (r.testsRun, COUNT['engines'], COUNT['steps'], COUNT['left'] or 'none'))
        bad = ['%s\n%s' % (t, e[-1500:]) for t, e in r.failures + r.errors]
        self.assertEqual(bad, [], '\n'.join(bad[:6]))
        self.assertGreater(COUNT['steps'], 1000)


def cases():
    with open(os.path.join(OLD, 'fixtures', 'input-layout-cases.json')) as f:
        return json.load(f)


def templates():
    with open(os.path.join(SHELL, 'input-layouts.json')) as f:
        return [t['layout'] for t in json.load(f)['templates']]


class MadeUp(unittest.TestCase):
    def test_sessions(self):
        hi = load('input_made_up', os.path.join(SHELL, 'hearth-input'))
        E = followed(hi)
        quiet = type('Out', (), {n: (lambda *a: None) for n in ('key', 'move', 'wheel', 'osd')})()
        layouts = [hi.validate_layout(x) for x in templates() + cases()['good']]
        before = COUNT['steps']
        for seed in range(240):
            r = random.Random(seed)
            e = E(quiet, layouts[seed % len(layouts)], {'sensitivity': r.choice((0.5, 1.0, 1.7)), 'gyro': r.random() < 0.3})
            now, down = 50.0, set()
            try:
                e.start(set(r.sample(hi.BUTTONS, 2)) - {'lt', 'rt'}, {'lt': r.choice((0, 1)), 'rt': 0})
                for _ in range(200):
                    dt = r.choice((0.008, 0.008, 0.03, 0.1, 0.4))
                    now += dt
                    k = r.random()
                    if k < 0.5:
                        b = r.choice([x for x in hi.BUTTONS if x not in ('lt', 'rt')]) if r.random() < 0.6 or not down else r.choice(sorted(down))
                        (down.discard if b in down else down.add)(b)
                        e.button(b, b in down, now)
                    elif k < 0.75:
                        e.set_axes(now, *(r.choice((0.0, 1.0, -1.0, r.uniform(-1, 1))) for _ in range(4)), r.choice((0.0, 0.3, 0.5, 1.0)), r.choice((0.0, 0.34, 1.0)))
                    elif k < 0.8:
                        e.gyro(*(r.uniform(-90, 90) for _ in range(3)))
                    elif k < 0.82:
                        e.set_prefs({'sensitivity': 1.0, 'gyro': r.random() < 0.5})
                    elif k < 0.83:
                        e.release_all()
                    e.tick(now, min(0.05, dt))
            except AssertionError as x:
                raise AssertionError('session %d: %s' % (seed, x)) from None
            finally:
                e._leave('done')
        print('::notice title=hearth-input in step::240 made-up sessions, %d steps, all the same' % (COUNT['steps'] - before))


class Validate(Pair):
    program = 'hearth-input'

    def test_every_layout(self):
        c = cases()
        for lay in templates() + c['good']:
            self.same('validate', '~/l.json', files={'l.json': json.dumps(lay)}, check=lambda r: self.assertEqual(r['exit'], 0))
        for lay, word in c['bad']:
            self.same('validate', '~/l.json', files={'l.json': json.dumps(lay)}, check=lambda r: self.assertIn(word, r['out']))

    def test_layouts_with_one_thing_changed(self):
        """Each template with something wrong put somewhere: the same words from both."""
        odd = [None, 5, 0, -1, 2.5, 1e9, True, 'x', 'key:', 'key:A+A', 'key:A+B+C+D+E', 'mouse:no', 'layer:gone', 'set:gone', 'radial', 'gyro:hold', '', 'k' * 90, [], ['key:A'], {}, {'press': 'none', 'nope': 1}, {'mode': 'x'}, "it's"]
        r = random.Random(7)

        def places(v, path=()):
            yield path
            for k, x in (v.items() if isinstance(v, dict) else enumerate(v) if isinstance(v, list) else ()):
                yield from places(x, path + (k,))
        for lay in templates() + [x for x in cases()['good'] if x]:
            all_places = [p for p in places(lay) if p]
            for p in r.sample(all_places, min(14, len(all_places))):
                bad = copy.deepcopy(lay)
                d = bad
                for k in p[:-1]:
                    d = d[k]
                d[p[-1]] = r.choice(odd)
                with self.subTest(p):
                    self.same('validate', '~/l.json', files={'l.json': json.dumps(bad)})

    def test_other_uses(self):
        self.same('nope')
        self.same('validate')
        self.same('validate', '~/gone.json')
        if not os.path.isdir('/run/user/%d' % os.getuid()):
            self.same('status')


if __name__ == '__main__':
    unittest.main()
