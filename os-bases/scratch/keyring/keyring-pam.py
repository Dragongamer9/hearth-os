"""Signing in and unlocking with the keyring in every bad state (checks.d/55-keyring.sh, as root in the started system): the right password
always gets in, in a time a person would wait, and a wrong one never does. PAM is asked the way greetd and the lock screen ask it."""
import ctypes as C
import os
import shutil
import subprocess
import sys
import time

ME, RIGHT, WRONG = 'krtest', 'right horse 5', 'wrong horse 5'
DAEMON, MODULE, KEEPER = '/bin/gnome-keyring-daemon', '/usr/lib/security/pam_gnome_keyring.so', '/usr/libexec/hearth/hearth-keyring'
RUN, HOME = '/run/t-keyring', '/run/t-krhome'
FILE = HOME + '/.local/share/keyrings/login.keyring'
MOST = 30       # seconds a sign-in may take when the keyring is stuck (each wait for it ends after 8)


class Message(C.Structure):
    _fields_ = [('style', C.c_int), ('msg', C.c_char_p)]


class Response(C.Structure):
    _fields_ = [('resp', C.c_void_p), ('code', C.c_int)]


CONV = C.CFUNCTYPE(C.c_int, C.c_int, C.POINTER(C.POINTER(Message)), C.POINTER(C.POINTER(Response)), C.c_void_p)


class Conv(C.Structure):
    _fields_ = [('conv', CONV), ('data', C.c_void_p)]


def ask(service, password, session):
    """In a program of its own: 0 = in, 1 = refused. (Its own, so a PAM part that hangs is ended.)"""
    pam, c = C.CDLL('libpam.so.0'), C.CDLL(None)
    c.calloc.restype = c.strdup.restype = C.c_void_p
    c.calloc.argtypes, c.strdup.argtypes = [C.c_size_t, C.c_size_t], [C.c_char_p]

    @CONV
    def talk(n, msgs, out, _):
        r = c.calloc(n, C.sizeof(Response))
        out[0] = C.cast(r, C.POINTER(Response))
        for i in range(n):
            if msgs[i].contents.style in (1, 2):
                out[0][i].resp = c.strdup(password.encode())
        return 0
    h, conv = C.c_void_p(), Conv(talk, None)
    if pam.pam_start(service.encode(), ME.encode(), C.byref(conv), C.byref(h)):
        return 2
    pam.pam_putenv(h, b'XDG_RUNTIME_DIR=' + RUN.encode())
    if pam.pam_authenticate(h, 0) or pam.pam_acct_mgmt(h, 0):
        return 1
    if session:
        if pam.pam_setcred(h, 2) or pam.pam_open_session(h, 0):
            return 1
        pam.pam_close_session(h, 0)
    pam.pam_end(h, 0)
    return 0


def tried(service, password, session):
    t = time.time()
    p = subprocess.Popen([sys.executable, __file__, 'ask', service, password, 'session' if session else ''], env=dict(os.environ, XDG_RUNTIME_DIR=RUN),
                         start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        code = p.wait(60)
    except subprocess.TimeoutExpired:
        p.kill()
        code = 'never ended'
    return code, time.time() - t


def stop_daemons():
    subprocess.run(['pkill', '-KILL', '-u', ME, '-f', 'gnome-keyring|keyring-stand'], check=False)
    shutil.rmtree(RUN, ignore_errors=True)
    os.mkdir(RUN, 0o700)
    os.chown(RUN, UID, GID)


def stand_in(text):
    os.rename(DAEMON, DAEMON + '.real')
    with open(DAEMON, 'w') as f:
        f.write('#!/bin/sh\n' + text + '\n')
    os.chmod(DAEMON, 0o755)


def away(path):
    os.rename(path, path + '.away')


def put_back():
    for p, end in ((DAEMON, '.real'), (DAEMON, '.away'), (MODULE, '.away'), (KEEPER, '.away')):
        if os.path.exists(p + end):
            os.replace(p + end, p)


def daemon(*how, password=None):
    """The real one, the person's, where the lock screen's PAM looks for it."""
    subprocess.run(['runuser', '-u', ME, '--', 'env', '-i', 'HOME=' + HOME, 'XDG_RUNTIME_DIR=' + RUN, 'PATH=/usr/bin:/bin', DAEMON, '--daemonize', '--components=secrets', *how],
                   input=(password or '').encode(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30, check=True)
    if not os.path.exists(RUN + '/keyring/control'):
        raise SystemExit('WRONG: the keyring didn\'t start: ' + str(os.listdir(RUN)))


def whole():
    """Whether the keyring's file is there with all of its start (its name, times, settings and rounds)."""
    try:
        with open(FILE, 'rb') as f:
            b = f.read()
    except OSError:
        return False
    return b.startswith(b'GnomeKeyring\n\r\0\n') and len(b) > 24 and len(b) >= 20 + 4 + int.from_bytes(b[20:24], 'big') + 24 + 12


def well():
    daemon('--unlock', password=RIGHT)
    # (the daemon says it's up, makes an empty file to hold the name, works out its key, and only then writes it)
    end = time.time() + 30
    while time.time() < end and not whole():
        time.sleep(0.1)
    if not whole():
        raise SystemExit('WRONG: no whole login.keyring was made in 30 s: ' + (str(os.path.getsize(FILE)) + ' bytes' if os.path.exists(FILE) else 'no file'))


def stuck():
    """A real one that answers nobody any more."""
    well()
    subprocess.run(['pkill', '-STOP', '-u', ME, '-f', 'gnome-keyring-daemon'], check=False)


def endless():
    """A file that says it needs four thousand million rounds: hours of work before the daemon answers."""
    well()
    stop_daemons()
    b = bytearray(open(FILE, 'rb').read())
    n = 20 + 4 + int.from_bytes(b[20:24], 'big') + 24       # its name, two times, two settings; then the rounds
    if not 400000 <= int.from_bytes(b[n:n + 4], 'big') < 500000:
        raise SystemExit('WRONG: the keyring\'s rounds aren\'t Hearth\'s: %d' % int.from_bytes(b[n:n + 4], 'big'))
    b[n:n + 4] = b'\xff\xff\xff\xf0'
    with open(FILE, 'r+b') as f:
        f.write(b)
    daemon()


def broken():
    d = os.path.dirname(FILE)
    os.makedirs(d, exist_ok=True)
    for f in ('login.keyring', 'login.keyring.bak'):
        with open(d + '/' + f, 'wb') as h:
            h.write(os.urandom(300))
    subprocess.run(['chown', '-R', '%d:%d' % (UID, GID), HOME], check=True)
    daemon()


STATES = [
    ('well', well),
    ('without PAM\'s part of it', lambda: away(MODULE)),
    ('without the keyring', lambda: away(DAEMON)),
    ('without hearth-keyring', lambda: away(KEEPER)),
    ('with a keyring that fails', lambda: stand_in('exit 1')),
    ('with a keyring that never starts', lambda: stand_in('exec sleep 300')),
    ('with a keyring that\'s stuck', stuck),
    ('with a keyring that works for hours', endless),
    ('with broken files', broken),
]


def main():
    global UID, GID
    keep = '/run/t-keyring-etc'
    os.makedirs(keep, exist_ok=True)
    for f in ('passwd', 'group', 'shadow'):
        shutil.copy2('/etc/' + f, keep)
    bad = 0
    try:
        subprocess.run(['useradd', '-m', '-d', HOME, '-u', '2345', ME], check=True)
        subprocess.run(['chpasswd'], input='%s:%s\n' % (ME, RIGHT), text=True, check=True)
        UID = GID = 2345
        GID = int(subprocess.run(['id', '-g', ME], capture_output=True, text=True, check=True).stdout)
        for name, make in STATES:
            shutil.rmtree(HOME + '/.local', ignore_errors=True)
            stop_daemons()
            make()
            said = []
            for what, service, password, session, want in (('signing in', 'greetd', RIGHT, True, 0), ('unlocking', 'login', RIGHT, False, 0),
                                                           ('a wrong password at sign-in', 'greetd', WRONG, True, 1), ('a wrong password at unlock', 'login', WRONG, False, 1)):
                code, took = tried(service, password, session)
                said.append('%s %.1f s' % (what, took))
                if code != want or took > MOST:
                    bad += 1
                    print('WRONG: %s, %s: %s after %.1f s' % (name, what, {0: 'let in', 1: 'refused'}.get(code, code), took))
            print('%s: %s' % (name, ', '.join(said)))
            put_back()
    finally:
        put_back()
        subprocess.run(['pkill', '-KILL', '-u', ME], check=False)
        for f in ('passwd', 'group', 'shadow'):
            shutil.copy2(keep + '/' + f, '/etc/' + f)
        for d in (keep, RUN, HOME):
            shutil.rmtree(d, ignore_errors=True)
    print('the keyring and signing in: ' + ('everything worked' if not bad else '%d wrong' % bad))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(ask(sys.argv[2], sys.argv[3], bool(sys.argv[4])) if sys.argv[1:2] == ['ask'] else main())
