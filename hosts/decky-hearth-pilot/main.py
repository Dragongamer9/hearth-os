"""Hearth Pilot's backend in Steam Game Mode (board "hh"; docs/PILOT.md, "On a handheld").

Runs as you inside Decky Loader. It only talks to the Hearth Pilot app from the Hearth Store (hearth-pilot): it never
hears, sees or sends anything itself. Talking, doing and stopping go through `hearth-pilot talk|do|stop|answer`, which
start Hearth Pilot without its bar when Game Mode can't draw one (bar.rs headless); what it's doing comes from the file
that Hearth Pilot keeps up to date then (engine.rs now_file, <runtime dir>/hearth-pilot-now.json), and what it did last
from its history (~/.local/share/hearth/pilot/history.json). Nothing is written here.

Keep the Hearth OS check and the load mark exactly as below: off Hearth OS nothing starts, and on Hearth OS the mark
(hearth-loaded.json after 30 s) tells plugin updates this version loaded.
"""
import asyncio
import json
import os
import pwd
import shutil
import socket
import subprocess
import sys

try:
    import decky
except ImportError:  # tests
    decky = None

_here = os.path.dirname(os.path.abspath(__file__))
for _p in (os.path.join(_here, '..', 'decky-shared'), _here):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import hearth_only  # noqa: E402

NAME = 'Hearth Pilot'
# The Store's copy first (hearth-part finds the newest of the Store's and the built-in one), then ~/.local/bin, then PATH.
PART = '/usr/libexec/hearth/hearth-part'
BUILT_IN = '/usr/libexec/hearth/apps/hearth-pilot'
MAX_SAY = 300
PHASES = ('idle', 'listening', 'thinking', 'working', 'asking', 'playing', 'done', 'problem')
SPEEDS = {'careful': 'Careful', 'balanced': 'Balanced', 'fastest': 'Fastest'}


def log(msg):
    if decky:
        decky.logger.info(msg)


def home():
    if decky and getattr(decky, 'DECKY_USER_HOME', None):
        return decky.DECKY_USER_HOME
    return os.environ.get('HOME') or os.path.expanduser('~')


def runtime_dir():
    d = os.environ.get('XDG_RUNTIME_DIR')
    if d:
        return d
    try:
        uid = pwd.getpwnam(os.path.basename(home())).pw_uid if os.getuid() == 0 else os.getuid()
    except KeyError:
        uid = os.getuid()
    return '/run/user/%d' % uid


def clean_env():
    """Decky's own library path would break hearth-pilot (and the whisper.cpp and PipeWire tools it runs)."""
    env = dict(os.environ)
    orig = env.pop('LD_LIBRARY_PATH_ORIG', None)
    env.pop('LD_LIBRARY_PATH', None)
    if orig:
        env['LD_LIBRARY_PATH'] = orig
    env['HOME'] = home()
    env['XDG_RUNTIME_DIR'] = runtime_dir()
    env.setdefault('DBUS_SESSION_BUS_ADDRESS', 'unix:path=%s/bus' % env['XDG_RUNTIME_DIR'])
    env['PATH'] = os.path.join(home(), '.local', 'bin') + ':' + env.get('PATH', '/usr/local/bin:/usr/bin:/bin')
    return env


def _runnable(p):
    return bool(p) and os.path.isfile(p) and os.access(p, os.X_OK)


def find(run=subprocess.run):
    """Where hearth-pilot is, or None when the Hearth Pilot app isn't installed (the panel then says so)."""
    if _runnable(PART):
        try:
            r = run([PART, 'path', 'hearth-pilot', BUILT_IN], capture_output=True, text=True, timeout=5, env=clean_env())
            p = (r.stdout or '').strip().splitlines()[-1:] if r.returncode == 0 else []
            if p and _runnable(p[0]):
                return p[0]
        except (OSError, subprocess.SubprocessError):
            pass
    p = shutil.which('hearth-pilot', path=clean_env()['PATH'])
    return p if _runnable(p) else None


def read_json(path):
    """A JSON file's contents, or None when it's missing or damaged (never written over here)."""
    try:
        with open(path, encoding='utf-8') as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def prefs():
    v = read_json(os.path.join(home(), '.config', 'nimbus', 'pilot.json'))
    return v if isinstance(v, dict) else {}


def speed_word(p):
    return SPEEDS.get(p.get('speed'), 'Balanced')


def secs(s):
    try:
        s = float(s)
    except (TypeError, ValueError):
        return ''
    if s < 0:
        return ''
    if s < 10:
        return ('%.1f s' % s).replace('.0 s', ' s') if s >= 1 else '%.1f s' % s
    if s < 90:
        return '%d s' % round(s)
    return '%d min' % round(s / 60)


def last_line(hist):
    """What it did last, as the board shows it: "Set brightness 40 %, fan Quiet · 0.3 s · no AI"."""
    jobs = hist.get('jobs') if isinstance(hist, dict) else None
    if not isinstance(jobs, list) or not jobs:
        return ''
    j = max((x for x in jobs if isinstance(x, dict)), key=lambda x: x.get('at') or 0, default=None)
    if not j:
        return ''
    what = str(j.get('did') or j.get('asked') or '').strip()
    if not what:
        return ''
    if len(what) > 90:
        what = what[:89].rstrip() + '…'
    parts = [what]
    t = secs(j.get('secs'))
    if t:
        parts.append(t)
    if j.get('noAi') is True:
        parts.append('no AI')
    return ' · '.join(parts)


def text(v, n=200):
    return str(v)[:n] if isinstance(v, (str, int, float)) else ''


def clean_now(v):
    """The now-file, kept to what the panel shows (a damaged or odd file reads as idle)."""
    if not isinstance(v, dict):
        return {'phase': 'idle', 'heard': '', 'said': '', 'step': '', 'ask': None, 'playing': False}
    phase = v.get('phase') if v.get('phase') in PHASES else 'idle'
    a = v.get('ask')
    ask = None
    if isinstance(a, dict) and text(a.get('question')):
        ask = {'question': text(a.get('question')), 'detail': text(a.get('detail'), 300),
               'yes': text(a.get('yes'), 40) or 'Yes', 'no': text(a.get('no'), 40) or 'No'}
    return {'phase': phase, 'heard': text(v.get('heard'), 300), 'said': text(v.get('said'), 300), 'step': text(v.get('step')),
            'ask': ask, 'playing': v.get('playing') is True}


def running(path=None):
    """Whether Hearth Pilot is answering on its socket right now (checked live, never remembered)."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(0.3)
    try:
        s.connect(path or os.path.join(runtime_dir(), 'hearth-pilot.sock'))
        return True
    except OSError:
        return False
    finally:
        s.close()


def state(exe=None, live=None):
    exe = find() if exe is None else exe
    p = prefs()
    on = running() if live is None else live
    now = clean_now(read_json(os.path.join(runtime_dir(), 'hearth-pilot-now.json')) if on else None)
    return {
        'have': bool(exe),
        'speed': speed_word(p),
        'chord': p.get('padChord') is not False,
        'last': last_line(read_json(os.path.join(home(), '.local', 'share', 'hearth', 'pilot', 'history.json'))),
        'running': on,
        'now': now,
    }


def say_clean(t):
    t = ' '.join(str(t or '').split())
    return t[:MAX_SAY]


def call(args, exe=None, run=subprocess.run):
    """Runs `hearth-pilot ARGS`; {"ok": True} or {"ok": False, "why": plain words}."""
    exe = exe or find()
    if not exe:
        return {'ok': False, 'why': 'Hearth Pilot isn’t installed. Get it from the Hearth Store in Desktop Mode.'}
    try:
        r = run([exe] + list(args), capture_output=True, text=True, timeout=10, env=clean_env())
    except subprocess.TimeoutExpired:
        return {'ok': False, 'why': 'Hearth Pilot didn’t answer in time. Try again in a moment.'}
    except OSError as e:
        return {'ok': False, 'why': 'Hearth Pilot couldn’t start: %s' % e.strerror}
    if r.returncode != 0:
        why = ((r.stderr or '').strip().splitlines() or ['Hearth Pilot couldn’t do that.'])[-1]
        return {'ok': False, 'why': why.replace('hearth-pilot: ', '')[:200]}
    return {'ok': True}


class Plugin:
    async def hearth_os(self):
        """Whether this is Hearth OS (the frontend shows the Hearth OS panel instead of the plugin when not)."""
        return hearth_only.status(log, NAME)

    async def state(self):
        return await asyncio.to_thread(state)

    async def talk(self):
        """Press A in the panel: listen now; it stops by itself when you stop talking."""
        return await asyncio.to_thread(call, ['talk'])

    async def say(self, words):
        t = say_clean(words)
        if not t:
            return {'ok': False, 'why': 'Nothing to do.'}
        return await asyncio.to_thread(call, ['do', t])

    async def stop(self):
        return await asyncio.to_thread(call, ['stop'])

    async def answer(self, yes):
        return await asyncio.to_thread(call, ['answer', 'yes' if yes is True else 'no'])

    async def _main(self):
        if not hearth_only.status(log, NAME)['ok']:
            return   # not Hearth OS: nothing starts (the panel says why)
        self._loaded = asyncio.get_running_loop().create_task(hearth_only.mark_loaded_later(decky))
        # Start Hearth Pilot so View + Guide works in Game Mode without opening the panel first. Only when the app is
        # installed and the controller chord is on; it runs without its bar here (nothing can be drawn over Game Mode).
        exe = await asyncio.to_thread(find)
        if exe and prefs().get('padChord') is not False:
            r = await asyncio.to_thread(call, ['wake'], exe)
            log('%s ready (%s)' % (NAME, 'listening for View + Guide' if r['ok'] else r['why']))
        else:
            log('%s ready (%s)' % (NAME, 'View + Guide is off' if exe else 'the Hearth Pilot app isn’t installed'))

    async def _unload(self):
        pass
