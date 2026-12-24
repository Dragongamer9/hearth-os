# Two of Hearth's own changes to GNOME Keyring; the files stay ones every GNOME Keyring can open.
# 1. A copied file is much slower to guess at: 400,000 to 500,000 rounds from your password to its key, not 1,000 to 4,096 (each file
#    says how many it used, so older ones open too and are written the new way at the next change).
f=pkcs11/secret-store/gkm-secret-binary.c
sed -i 's/hash_iterations = g_random_int_range (1000, 4096);/hash_iterations = g_random_int_range (400000, 500000);/' "$f"
[ "$(grep -c 'g_random_int_range (400000, 500000)' "$f")" = 1 ] || { echo "error: GNOME Keyring's $f changed: look at recipes/patches/gnome-keyring.sh"; exit 1; }
# 2. An account without a password doesn't get an unencrypted keyring by itself: the first app that saves something asks.
f=daemon/login/gkd-login.c
sed -i 's|^\t} else if (!login) {$|\t} else if (!login \&\& !master[0]) {\n\t\tg_message ("no password: the login keyring is made when an app first asks");\n\n&|' "$f"
[ "$(grep -c '!login && !master\[0\]' "$f")" = 1 ] || { echo "error: GNOME Keyring's $f changed: look at recipes/patches/gnome-keyring.sh"; exit 1; }
# 3. A stuck keyring never keeps anybody out: PAM's part waited for it for ever, at the login screen and the lock screen. Now 8 seconds,
#    then the sign-in goes on without it (every line for it in session/pam.d is optional).
python3 - pam/gkr-pam-client.c pam/gkr-pam-module.c <<'PY' || { echo "error: GNOME Keyring's PAM part changed: look at recipes/patches/gnome-keyring.sh"; exit 1; }
import sys
def change(path, *pairs):
    s = open(path).read()
    for old, new, times in pairs:
        if s.count(old) != times:
            sys.exit('%s: %r is there %d times' % (path, old, s.count(old)))
        s = s.replace(old, new)
    open(path, 'w').write(s)
change(sys.argv[1],
    ('if (errno == EAGAIN)', 'if (errno == EINTR)', 2),   # (on a socket with a time limit EAGAIN is "time's up")
    ('#include <sys/socket.h>\n', '#include <sys/socket.h>\n#include <sys/time.h>\n', 1),
    ('\t/* close on exec */\n\tfcntl (sock, F_SETFD, 1);\n', """\t/* close on exec */
\tfcntl (sock, F_SETFD, 1);

\t/* Hearth: never longer than this, whatever state the daemon is in */
\t{
\t\tstruct timeval most = { 8, 0 };
\t\tsetsockopt (sock, SOL_SOCKET, SO_RCVTIMEO, &most, sizeof (most));
\t\tsetsockopt (sock, SOL_SOCKET, SO_SNDTIMEO, &most, sizeof (most));
\t}
""", 1))
change(sys.argv[2],
    ('#include <unistd.h>\n', '#include <unistd.h>\n#include <poll.h>\n#include <time.h>\n', 1),
    ('static char*\nread_string (int fd)\n', """/* Hearth: when to stop waiting for the daemon (CLOCK_MONOTONIC, milliseconds) */
static long long give_up;

static long long
now_ms (void)
{
\tstruct timespec t;
\tclock_gettime (CLOCK_MONOTONIC, &t);
\treturn t.tv_sec * 1000LL + t.tv_nsec / 1000000;
}

static int
time_left (void)
{
\tlong long left = give_up - now_ms ();
\treturn left > 0 ? (int)left : 0;
}

static char*
read_string (int fd)
""", 1),
    ('\t\tr = read (fd, buf, sizeof (buf));\n', """\t\tstruct pollfd p = { fd, POLLIN, 0 };
\t\tr = poll (&p, 1, time_left ());
\t\tif (r < 0 && errno == EINTR)
\t\t\tcontinue;
\t\tif (r == 0) {
\t\t\tfree_safe (ret);
\t\t\terrno = ETIMEDOUT;
\t\t\treturn NULL;
\t\t}
\t\tr = read (fd, buf, sizeof (buf));
""", 1),
    ('\t/* Start up daemon child process */\n', '\tgive_up = now_ms () + 8000;\n\n\t/* Start up daemon child process */\n', 1),
    ("""\t\tsyslog (GKR_LOG_ERR, "gkr-pam: couldn't read data from gnome-keyring-daemon: %s", 
\t\t        strerror (errno));
\t\tgoto done;
""", """\t\tsyslog (GKR_LOG_ERR, "gkr-pam: couldn't read data from gnome-keyring-daemon: %s", 
\t\t        strerror (errno));
\t\tkill (pid, SIGKILL);
\t\twaitpid (pid, &status, 0);
\t\tgoto done;
""", 1),
    ('\tif (waitpid (pid, &status, 0) < 0) {\n', """\twhile ((failed = waitpid (pid, &status, WNOHANG)) == 0) {
\t\tif (time_left () == 0)
\t\t\tkill (pid, SIGKILL);
\t\tusleep (10000);
\t}
\tif (failed < 0) {
""", 1))
PY
