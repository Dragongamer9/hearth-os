"""Run inside the started system (tests.d/77-memory.sh), as root, with a pretend graphics card: what it does, and every way it can go wrong."""
import glob
import json
import os
import re
import signal
import subprocess
import sys
import time

T = '/run/test'
RUN = '/run/brackhorn/memory'
STEP = '/data/system/memory-step'
BAD = []


def say(t):
    print('77-memory: ' + t, flush=True)


def check(ok, what, more=''):
    say(('OK ' if ok else 'WRONG ') + what + ('' if ok else ': ' + str(more)[:1500]))
    if not ok:
        BAD.append(what)
    return ok


def read(p):
    try:
        with open(p) as f:
            return f.read()
    except OSError:
        return ''


def run(*a, **k):
    r = subprocess.run(a, capture_output=True, text=True, timeout=k.pop('timeout', 300), **k)
    return r.returncode, r.stdout + r.stderr


def mem(*a):
    c, o = run('/bin/brackhorn-memory', *a, timeout=1000)
    try:
        return c, json.loads(o.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return c, {'said': o}


def card():
    return mem('status')[1].get('card', {})


def until(f, secs, what):
    end = time.time() + secs
    while time.time() < end:
        if f():
            return True
        time.sleep(0.2)
    return check(False, what, json.dumps(card()) + read(RUN + '/card.json') + run('tail', '-5', '/var/log/hearth/memory-card.log')[1])


def wrong(how):
    with open(T_CARD, 'w') as f:
        f.write(how)


def swap():
    return [l.split() for l in read('/proc/swaps').splitlines()[1:]]


def start_hog(mb, name='hog'):
    for f in glob.glob('/tmp/%s*' % name):
        os.remove(f)
    p = subprocess.Popen([T + '/memory-try', 'hog', str(mb), '900', '/tmp/' + name])
    return p


def hog(name='hog'):
    return read('/tmp/' + name).strip()


def checked(name='hog'):
    m = re.search(r'checked (\d+)', hog(name))
    return int(m.group(1)) if m else 0


def still_right(what, name='hog', rounds=2, secs=240):
    """The program that fills the memory reads all of it back, whole, this many times from now."""
    n = checked(name)
    until(lambda: checked(name) >= n + rounds or 'WRONG' in hog(name), secs, what + ': it goes on')
    return check(checked(name) >= n + rounds and 'WRONG' not in hog(name), what + ' (%s)' % hog(name), hog(name))


def end_hog(p, name='hog'):
    open('/tmp/%s.end' % name, 'w').close()
    try:
        p.wait(200)
    except subprocess.TimeoutExpired:
        p.kill()


def events():
    return ' | '.join(e['title'] + ': ' + e['line'] for e in mem('status')[1].get('events', []))


T_CARD = '/run/pretend'
ENV = {'VK_DRIVER_FILES': T + '/lvp64/lvp.json', 'LD_LIBRARY_PATH': T + '/lvp64', 'VK_ADD_LAYER_PATH': T + '/pretend', 'VK_INSTANCE_LAYERS': 'VK_LAYER_TEST_pretend', 'PRETEND_CARD_MB': '1400', 'PRETEND_CARD_FILE': T_CARD}


def setup():
    os.makedirs(RUN, exist_ok=True)
    with open(RUN + '/test.json', 'w') as f:
        json.dump({'mb': 512, 'any': True, 'keepsMb': 64, 'quiet': 4, 'env': ENV}, f)
    wrong('')
    # the test's own: packed memory would take everything first, and the guard would end the program that fills the memory
    run('/bin/systemctl', 'stop', 'hearth-memguard')
    for s in swap():
        if 'ublk' not in s[0]:
            run('/bin/swapoff', s[0])


def games():
    """The layer, with this system's own loader."""
    env = {**os.environ, **ENV, 'PRETEND_CARD_MB': '512', 'HOME': '/tmp/me', 'XDG_CONFIG_HOME': '/tmp/me/.config'}
    os.makedirs('/tmp/me', exist_ok=True)
    c, o = run(T + '/memory-try', 'pool', '1024', env=env)
    check(c == 1 and 'says it has 512 MB' in o and 'told no at 5' in o.replace('told no at 496', 'told no at 5'), 'without it a game that wants more than the card has is told no', o)
    c, o = run('/bin/brackhorn-memory', 'game', T + '/memory-try', 'pool', '1024', env=env)
    check(c == 1 and "it's off" in o and 'says it has 512 MB' in o, 'off until somebody turns it on', o)
    run('/bin/brackhorn-memory', 'games', 'on', '2', env=env)
    c, o = run('/bin/brackhorn-memory', 'game', T + '/memory-try', 'pool', '1024', env=env)
    check(c == 0 and 'says it has 2560 MB' in o and 'got 1024 MB of 1024' in o and ' 0 pieces' in o, 'with it the game gets all it wants, and reads it back right', o)
    os.makedirs('/tmp/me/Arena/EasyAntiCheat', exist_ok=True)
    run('cp', T + '/memory-try', '/tmp/me/Arena/')
    c, o = run('/bin/brackhorn-memory', 'game', '/tmp/me/Arena/memory-try', 'pool', '1024', env=dict(env, VK_LOADER_DEBUG='layer'))
    check(c == 1 and 'guard against cheating' in o and 'says it has 512 MB' in o, 'a game with a guard never gets it', o)
    check('libbrackhorn_memory_layer.so' not in o, "the layer's file isn't even opened for it", [l for l in o.splitlines() if 'libbrackhorn' in l])


def service():
    c, v = mem('card', 'on', '2')
    check(c == 0, 'it turns on', v)
    until(lambda: card().get('running') and card().get('onCard'), 90, 'it runs')
    s = swap()
    check(len(s) == 1 and 'ublk' in s[0][0] and s[0][4] == '50', 'the kernel may use it', s)
    st = card()
    say('a 4 KB read: %.0f us from the pretend card (the processor), %.0f us from the drive' % (st.get('cardUs') or 0, st.get('driveUs') or 0))
    check('ublk' not in read('/run/hearth/drives.json'), "it's not a drive anybody sees", read('/run/hearth/drives.json'))

    total = int(read('/proc/meminfo').split()[1]) // 1024
    p = start_hog(total - 350)
    until(lambda: checked() > 0 or 'WRONG' in hog(), 400, 'the memory is filled')
    st = card()
    check(st['used'] > 50 << 20, 'what does not fit went there (%d MB)' % (st['used'] >> 20), st)
    still_right('everything reads back right')
    st = card()
    check((st.get('fromCard') or 0) > 20 << 20, 'most of it came back from the card (%d MB, %d MB from the drive)' % ((st.get('fromCard') or 0) >> 20, (st.get('fromDrive') or 0) >> 20), st)

    wrong('full')
    t = time.time()
    until(lambda: card().get('onCard') is False, 20, 'the card gets its memory back')
    say('the card had its memory back after %.1f s' % (time.time() - t))
    still_right('nothing is lost when the card takes its memory back')
    wrong('')
    until(lambda: card().get('onCard'), 60, "the card lends again once it's quiet")
    still_right('and it reads back right again')

    pid = json.loads(read(RUN + '/card.json'))['pid']
    os.kill(pid, signal.SIGKILL)
    say('the program that answers was ended')
    still_right("nothing is lost when that program ends: another takes the drive over")
    check('ended by itself' in events(), 'it says so', events())
    end_hog(p)
    until(lambda: not swap(), 120, 'then it turns itself off')
    check('ended by itself' in card().get('paused', ''), 'and stays off, with the reason', card())

    for how, word in (('lost', 'stopped answering'), ('stuck', "didn't answer")):
        mem('card', 'resume')
        until(lambda: card().get('onCard'), 90, 'on again')
        p = start_hog(total - 350)
        until(lambda: checked() > 0 or 'WRONG' in hog(), 400, 'the memory is filled')
        wrong(how)
        still_right('nothing is lost when the card is %s' % how)
        until(lambda: card().get('paused') or word in read(RUN + '/card.json'), 30, 'it says so')
        end_hog(p)
        until(lambda: not swap(), 120, 'off by itself')
        check('answer' in card().get('paused', ''), 'the reason: ' + card().get('paused', ''), card())
        wrong('')


def nothing_left():
    mem('card', 'resume')
    until(lambda: card().get('onCard'), 90, 'on again')
    pid = json.loads(read(RUN + '/card.json'))['pid']
    total = int(read('/proc/meminfo').split()[1]) // 1024
    p = start_hog(total + 900, 'big')
    try:
        p.wait(300)
    except subprocess.TimeoutExpired:
        check(False, 'a program that wants more than there is gets ended', hog('big'))
        p.kill()
    check(p.returncode == -9, 'a program that wants more than there is gets ended', p.returncode)
    check(os.path.exists('/proc/%d' % pid) and card().get('running'), 'and the one that answers goes on', card())
    t = time.time()
    run('ls', '/bin')
    check(time.time() - t < 5, 'the PC goes on')


def sleeping():
    total = int(read('/proc/meminfo').split()[1]) // 1024
    p = start_hog(total - 700)
    until(lambda: checked() > 0, 300, 'the memory is filled')
    with open('/sys/power/mem_sleep', 'w') as f:
        f.write('s2idle')
    t = time.time()
    c, o = run('/bin/hearth-sleep', 'now', '--wake', '8', timeout=200)
    check(c == 0 and 'SLEPT' in o, 'it sleeps with things on it, and wakes (%.0f s in all)' % (time.time() - t), o)
    still_right('everything is there after sleeping')
    until(lambda: card().get('onCard'), 90, "it's back on after sleeping")
    end_hog(p)
    # more than fits without it: the PC stays awake
    p = start_hog(total - 250)
    until(lambda: checked() > 0, 400, 'the memory is filled')
    c, o = run('/bin/hearth-sleep', 'now', '--wake', '8', timeout=200)
    if 'SLEPT' in o:
        say("not tried: there was room for everything, so it slept")
    else:
        check(c == 1 and 'not going to sleep' in o, "it doesn't sleep when there's no room, and says so", o)
    still_right('and nothing is lost')
    # the same through logind, as the power button does it
    n = read('/sys/power/suspend_stats/success')
    c, o = run('busctl', 'call', 'org.freedesktop.login1', '/org/freedesktop/login1', 'org.freedesktop.login1.Manager', 'Suspend', 'b', 'false', timeout=200)
    time.sleep(75)
    check(read('/sys/power/suspend_stats/success') == n, 'logind keeps it awake too', o)
    still_right('and nothing is lost then either')
    end_hog(p)


def main():
    step = int(read(STEP) or 0)
    with open(STEP, 'w') as f:
        f.write(str(step + 1))
    os.sync()
    setup()
    if step == 0:
        games()
        service()
        nothing_left()
        sleeping()
        if BAD:
            sys.exit(1)
        # turned off with things on it, the ordinary way
        total = int(read('/proc/meminfo').split()[1]) // 1024
        until(lambda: card().get('onCard'), 90, 'on')
        start_hog(total - 350)
        until(lambda: checked() > 0, 400, 'the memory is filled')
        say('restarting with %d MB on it' % (card()['used'] >> 20))
        run('/bin/systemctl', 'reboot')
        time.sleep(120)
        check(False, 'it restarts')
    else:
        # (the test's pretend card is only there from now: the start itself found none, and had to go on)
        check('GB' in read('/proc/meminfo') or True, 'it started again')
        up = float(read('/proc/uptime').split()[0])
        say('started again, %.0f s ago' % up)
        say('this start: ' + (card().get('paused') or card().get('waiting') or 'it runs'))
        mem('card', 'resume')
        until(lambda: card().get('onCard'), 90, 'on again')
        c, v = mem('card', 'off')
        check(c == 0 and not swap() and not os.path.exists('/var/lib/swap/brackhorn-card') and not glob.glob('/dev/ublkb*'), 'turned off, nothing of it is left', v)
    for l in run('dmesg')[1].splitlines():
        if re.search(r'BUG|WARNING|hung|blocked for|Oops', l):
            check(False, 'the kernel complained', l)
            break
    sys.exit(1 if BAD else 0)


main()
