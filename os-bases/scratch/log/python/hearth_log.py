"""What Hearth's Python helpers tell the one log (../../LOGS.md). Python loads this at every start (hearth_log.pth, beside it in Python's own
folder) and it leaves at once, unless what's started is one of Hearth's own programs. Then the log gets, without a change to any helper: what broke it
and where, how it ended when that wasn't well, that one that stays started and ended, that one took long, and each setting it saved, old and new
(hearth_settings_io.py). Only Hearth's own words: a text is kept as far as it stands in the helper itself or is one of the system's error words,
the rest is "[…]" (as onelog.rs does for the apps). Nothing here waits, and nothing here may ever break what it tells about."""
import sys

OURS = ('/usr/share/nimbus/', '/usr/libexec/nimbus/', '/usr/libexec/hearth/', '/usr/libexec/hearth-recovery/', '/usr/share/hearth-recovery/', '/usr/share/hearth/')
STAY = {'serve', 'watch', 'guard', 'daemon', 'monitor', 'listen', 'run', 'loop'}
SLOW_S = 8
# Those that change the PC for everybody (root's, and the Store's): what they did is a line when it went well too. Not what comes round every minute.
ACTS = {'hearth-home-server-helper', 'hearth-admin', 'hearth-server-rules', 'hearth-server-dns', 'hearth-store', 'hearth-storage-helper'}
LOOKS = ('status', 'get', 'list', 'check', 'info', 'tick', 'services', 'power', 'drives', 'updates', 'read', 'fans', 'search', 'details', 'catalog', 'show', 'restore-points', 'app', 'category', 'sources', 'pics')


def script():
    """The program that's being started, when it's one of Hearth's."""
    a = getattr(sys, 'orig_argv', None) or []
    for i, w in enumerate(a[1:], 1):
        if w in ('-c', '-m'):
            return '', []
        if not w.startswith('-'):
            if w.startswith(OURS) or '/hearth/parts/' in w or '/hearth-log-test/' in w:
                return w, a[i + 1:]
            return '', []
    return '', []


def start(path, args):
    import atexit
    import os
    import re
    import time
    run_dir = os.environ.get('HEARTH_LOG_RUN') or '/run/hearth/log'
    if not os.path.isdir(run_dir):
        return None
    begun = time.monotonic()
    part = re.sub(r'\.py$', '', os.path.basename(path))
    part = part[7:] if part.startswith('hearth-') and len(part) > 9 else part
    verb = args[0] if args and re.fullmatch(r'[a-z][a-z-]{1,29}', args[0]) else ''
    name = os.path.basename(path) + (' ' + verb if verb else '')
    state = {'code': None, 'broke': False}

    def say(level, what, ended='', ms=None, of=part):
        try:
            import json     # (only once there's something to say: most helpers have nothing)
            import socket
            with open('/proc/uptime') as f:
                up = int(float(f.read().split()[0]) * 1000)
            line = json.dumps({'t': int(time.time() * 1000), 'b': up, 'l': level, 'p': of, 'n': os.getpid(), 'u': os.getuid(),
                               'w': what[:1500], 'e': ended[:1500], 'd': ms}).encode()
            try:
                with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as s:
                    s.setblocking(False)
                    s.sendto(line, os.path.join(run_dir, 'in'))
            except OSError:
                p = os.path.join(run_dir, 'waiting', '%d.jsonl' % os.getuid())
                if not os.path.exists(p) or os.path.getsize(p) < 512 << 10:
                    fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_NOFOLLOW, 0o600)
                    try:
                        os.write(fd, line + b'\n')
                    finally:
                        os.close(fd)
        except Exception:       # noqa: BLE001 (never the helper's trouble)
            pass

    def ours():
        """The helper's own source, and that of what it uses of Hearth's."""
        text = ['\n'.join(os.strerror(n) for n in range(1, 134))]
        files = {path} | {getattr(m, '__file__', None) or '' for m in list(sys.modules.values())}
        here = os.path.dirname(os.path.realpath(path))
        for f in files:
            if f == path or os.path.dirname(os.path.realpath(f)) == here:
                try:
                    with open(f, encoding='utf-8', errors='replace') as h:
                        text.append(h.read())
                except OSError:
                    pass
        return text

    def keep(text, own=None):
        own = own or ours()
        w, out, i = str(text).split()[:80], [], 0
        while i < len(w):
            j = i
            while j < len(w) and any(' '.join(w[i:j + 1]) in o for o in own):
                j += 1
            one = ' '.join(w[i:max(j, i + 1)])
            bare = one.strip('()[]"\'.,:;%')
            if j > i + 1 or (j == i + 1 and len(one) > 3) or re.fullmatch(r'[\d.,:]{1,6}', bare):
                out.append(one)
            elif not out or out[-1] != '[…]':
                out.append('[…]')
            i = max(j, i + 1)
        return ' '.join(out)

    was_hook, was_exit = sys.excepthook, sys.exit

    def broke(kind, e, tb):
        try:
            state['broke'] = True
            if not issubclass(kind, KeyboardInterrupt):
                at = tb
                while at and at.tb_next:
                    at = at.tb_next
                where = ' at %s:%d' % (os.path.basename(at.tb_frame.f_code.co_filename), at.tb_lineno) if at else ''
                say('crash', '%s broke: %s: %s%s' % (name, kind.__name__, keep(e), where), '', int((time.monotonic() - begun) * 1000))
        except Exception:       # noqa: BLE001
            pass
        was_hook(kind, e, tb)

    def leave(code=None):
        state['code'] = code
        was_exit(code)

    def over():
        ms, code = int((time.monotonic() - begun) * 1000), state['code']
        if state['broke']:
            return
        if code not in (None, 0, False):
            say('error', name, 'it ended with %s' % (code if isinstance(code, int) else keep(code)), ms)
        elif stays:
            say('info', '%s ends' % name, '', ms)
        elif acts:
            say('info', name, 'done', ms)
        elif ms > SLOW_S * 1000:
            say('warn', '%s took long' % name, 'done', ms)

    acts = os.path.basename(path) in ACTS and verb not in LOOKS and not verb.endswith(('-status', '-list', '-info'))
    # (for these, `run` is doing it once: "backup run")
    stays = verb in STAY and not acts
    if stays:
        say('info', '%s starts' % name)
    sys.excepthook, sys.exit = broke, leave
    pid = os.getpid()
    # (a child it forked isn't it)
    atexit.register(lambda: over() if os.getpid() == pid else None)

    def plain(key, v):
        theirs = re.search(r'path|wallpaper|place|city|town|lat|lon|text|note|word|name|title|url|home|custom|key|code|pass', str(key), re.I)
        if v is None:
            return 'not set'
        if isinstance(v, bool):
            return 'true' if v else 'false'
        if isinstance(v, (dict, list)):
            return '(a list)'
        if v == '':
            return 'the usual'
        if not theirs and (isinstance(v, (int, float)) or re.fullmatch(r'[A-Za-z0-9#:_-]{1,32}', str(v))):
            return str(v)
        return '(their own)'

    def setting(file, before, after):
        """hearth_settings_io.py: FILE had BEFORE in it and has AFTER now."""
        try:
            if os.path.basename(file) in ('settings-history.json',) or '/state/' in file:
                return
            keys = sorted({str(k) for k in list(before) + list(after) if before.get(k) != after.get(k)})
            said = ['%s was %s, now %s' % (k, plain(k, before.get(k)), plain(k, after.get(k))) for k in keys if re.fullmatch(r'\w{1,40}', k)][:8]
            if keys:
                more = len(keys) - len(said)
                say('info', 'a setting is saved in %s: %s%s' % (os.path.basename(file), '; '.join(said), ' (and %d more)' % more if more else ''))
        except Exception:       # noqa: BLE001
            pass

    return {'say': say, 'keep': keep, 'setting': setting}


try:
    _p, _a = script()
    _on = start(_p, _a) if _p else None
except Exception:               # noqa: BLE001
    _on = None
setting = _on['setting'] if _on else None
say = _on['say'] if _on else (lambda *a, **k: None)
keep = _on['keep'] if _on else (lambda t, own=None: '')
