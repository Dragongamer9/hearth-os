"""The name people read, looked at (day.py's part "words", tests.d/38-words-seen.sh): the pages whose words got longer, at 100 and at 150 percent, and apps
as the Store sends them, one file for this system and for Hearth OS on Debian, which say the right name on each. The copies come along in
/usr/share/test-copies (the small try makes them from the sources as they are, without brand.py)."""
import re
import time

COPIES = '/usr/share/test-copies'


def old(words):
    return re.findall(r'\bHearth\b', words)


def pages(d, percent):
    pc = d.pc
    out = d.session('wlr-randr | head -1 | cut -d" " -f1')[0].strip().split('\n')[-1]
    d.session('wlr-randr --output %s --scale %s' % (out, percent / 100))
    time.sleep(4)
    d.check('%d %%' % percent, ('%.2f' % (percent / 100)) in d.session('wlr-randr | grep -i scale')[0], d.session('wlr-randr')[0])
    said = {}

    def look(name, *need):
        d.shot('%d-%s' % (percent, name))
        said[name] = pc.words
        d.check('%s at %d %% says its words whole' % (name, percent), all(pc.shows(n) for n in need), pc.words[:400])
    mantel = 'timeout 8 hearth-mantel-ipc call '
    for n, place in (('main', 0), ('main', 3), ('quick', 0), ('apps', 0)):
        d.session(mantel + 'ring at %s %d' % (n, place))
        time.sleep(1.5)
        look('ring-%s-%d' % (n, place), *(['Brackhorn'] if n != 'main' else []))
        d.say('the ring: ' + d.session(mantel + 'ring state')[0][:300])
        d.session(mantel + 'ring close')
        time.sleep(0.6)
    for style in ('flame', 'logo'):
        d.session(mantel + 'splash preview ' + style)
        time.sleep(0.5)     # (it goes after two and a half seconds)
        # (the same word at the same size on both; on the glow it can't be read back off a picture)
        look('splash-' + style, *(['Brackhorn'] if style == 'logo' else []))
        time.sleep(3)
    for page, look_of in (('home', ''), ('parts', ''), ('updates', ''), ('theirs', 'HEARTH_STORE_LOOK=brackhorn')):
        d.opened('env', look_of, 'hearth-store-app', '--mouse', '--page', page)
        time.sleep(10)
        look('store-' + page, 'Brackhorn')
        d.say('in the rail on the left: %s' % {w: pc.find(w, right=pc.w * 0.06) is not None for w in ('Brackhorn', 'Settings', 'Library')})
        d.windows_closed()
        time.sleep(1)
    d.opened('hearth-terminal', '-e', 'sh', '-c', '"hearthfetch; sleep 30"')
    time.sleep(8)
    look('fetch')
    d.windows_closed()
    for n, w in said.items():
        if n.startswith('store'):       # (the apps' own names there come from the Store's list)
            continue
        d.check('%s at %d %% says no Hearth' % (n, percent), not old(w), w[:500])


def copies(d):
    pc = d.pc
    # (the Store's own command, with a curl that has the file already: it takes only what's on the internet)
    d.session('mkdir -p /tmp/net; printf "#!/bin/sh\\nfor a; do case \\$last in -o) o=\\$a;; esac; last=\\$a; done; exec cp %s/\\${last##*/} \\$o\\n" > /tmp/net/curl; chmod +x /tmp/net/curl' % COPIES)
    for name, inner in (('hearth-store-app', 'hearth-store-app'), ('hearth-tools', 'hearth-tools'), ('mantel', 'shell')):
        t, c = d.session('PATH=/tmp/net:$PATH; f=%s/%s.tar.gz; hearth-part install %s 9.1 https://x/%s.tar.gz $(sha256sum < $f | cut -c1-64) 1.18 %s' % (COPIES, name, name, name, inner), 120)
        if c == 127:
            t, c = d.session('PATH=/tmp/net:$PATH; f=%s/%s.tar.gz; /usr/libexec/hearth/hearth-part install %s 9.1 https://x/%s.tar.gz $(sha256sum < $f | cut -c1-64) 1.18 %s' % (COPIES, name, name, name, inner), 120)
        d.check('the Store\'s copy of %s is put in' % name, c == 0, t)
    at = d.HOME + '/.local/share/hearth/parts'
    t = pc.run('cd %s/mantel/9.1 && ls && grep -c "Brackhorn" shell/SigninSplash.qml shell/RadialMenu.qml; grep -ho "Hearth\\"" shell/SigninSplash.qml shell/RadialMenu.qml' % at)[0]
    d.check("Mantel's copy has this system's words, and nothing beside them", 'brackhorn' not in t.split('SigninSplash')[0] and 'qml:0' not in t and 'Hearth"' not in t, t)
    for name, args in (('hearth-store-app', '--help'), ('hearth-store-app', '--version')):
        here, there = (d.session('%s %s/%s/9.1/%s %s' % (e, at, name, name, args))[0] for e in ('', 'HEARTH_SAYS=hearth'))
        d.check('the same file says Brackhorn here and Hearth there (%s)' % args, 'Brackhorn' in here and not old(here) and old(there) and 'rackhorn' not in there, (here, there))
    for name, args in (('hearth-store-app', '--mouse --page parts'), ('hearth-tools', '--app welcome')):
        for says, env in (('Brackhorn', ''), ('Hearth', 'HEARTH_SAYS=hearth')):
            d.opened('env', env, '%s/%s/9.1/%s' % (at, name, name), *args.split())
            time.sleep(11)
            d.shot('copy-%s-%s' % (name, says))
            other = 'Hearth' if says == 'Brackhorn' else 'Brackhorn'
            # (what's behind the window says its own)
            d.check('%s from the Store says %s' % (name, says), pc.shows(says) and (name == 'hearth-store-app' or not pc.shows(other)), pc.words[:600])
            d.windows_closed()
            time.sleep(1)


def words(d):
    copies(d)
    for percent in (100, 150):
        pages(d, percent)


def run(day):
    import store_day
    words(store_day.Day(day))
