"""Signs in on the from-scratch system in a virtual PC, with Lumen as the desktop, and uses it with keys and a mouse.   lumen_try.py SCRATCH OUT MORE soft|card"""
import os, subprocess, sys, time
S, OUT, MORE, HOW = sys.argv[1:5]
sys.path.insert(0, S + '/qt')
from hand import Hand, check, fails, say
os.environ['PC_SIZE'] = '1920x1080'
with open('first.gz', 'wb') as f:
    for p in (OUT + '/initramfs.cpio.gz', MORE): f.write(open(p, 'rb').read())
subprocess.run('rm -f d.img; truncate -s 20G d.img; printf \'label: gpt\\nstart=2048, size=41938944, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="HEARTH-DATA"\\n\' | sfdisk -q d.img; mkfs.ext4 -q -F -L HEARTH-DATA -E offset=1048576 d.img 20969472k', shell=True, check=True)
pc = Hand('lumen-' + HOW, ['-qmp', 'unix:qmp.sock,server=on,wait=off', '-kernel', OUT + '/bzImage', '-initrd', 'first.gz', '-append', 'console=ttyS0 panic=-1 loglevel=4 hearth.test.shell=ttyS1'], ['d.img'], gl=HOW == 'card')
def end():
    try:
        for c in ('cat /tmp/lumen-env.txt', 'tail -c 9000 /tmp/lumen.log', 'cat /home/*/.local/state/lumen/*.log | tail -c 6000', 'tail -20 /run/log/login.log /run/log/logind.log', 'ps -eo pid,user,rss,pcpu,args --sort=-rss | cut -c1-140 | head -24', 'dmesg | tail -12'):
            print('$ ' + c); print(pc.run(c, 40)[0], flush=True)
    finally: pc.p.kill(); print('lumen %s: %s' % (HOW, 'everything worked' if not fails else '; '.join(fails)))
    sys.exit(bool(fails))
pc.lost = end
if not check('it starts', pc.listen()) or not check("the first start's page", pc.until('ls /run/user/*/hearth-greeter-ready', 200)): end()
time.sleep(5)
pc.type('Chris Test'); pc.key('ret', 'ret'); time.sleep(1); pc.type('correcthorse'); pc.key('ret'); pc.type('correcthorse'); pc.key('ret')
if not check('Lumen runs after signing in', pc.until('pgrep -x lumen', 120)): pc.see('lumen-%s-0-nothing' % HOW); end()
time.sleep(15)
check('and keeps running', pc.run('grep -c "== start" /tmp/lumen.log')[0].strip() == '1')
n = pc.see('lumen-%s-1-desktop' % HOW); check('the desktop is on the screen', n > 3)
pc.take_mouse()
def app(cmd):
    pc.run("su -s /bin/sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=$(ls /run/user/1000 | grep -xE \"wayland-[0-9]+\" | head -1) DISPLAY=:0 PATH=/usr/lib/lumen:$PATH; setsid %s >>/tmp/apps.log 2>&1 &' chris" % cmd)
print(pc.run('ls /usr/libexec/hearth/apps | tr "\\n" " "; ls /usr/share/applications | wc -l; grep -lE "Hearth (Store|Settings|Forge|Files)" /usr/share/applications/*.desktop | head; grep -h ^Exec $(grep -lE "^Name=(Hearth )?(Store|Settings|Forge|Files|Firefox)" /usr/share/applications/*.desktop)')[0])
for i, (name, cmd) in enumerate([('settings', '/usr/libexec/hearth/apps/hearth-settings-app'), ('store', '/usr/libexec/hearth/apps/hearth-store-app'), ('files', '/usr/libexec/hearth/apps/hearth-files-app'), ('xclock', 'hearth-calculator'), ('lumen-settings', 'lumen-network'), ('bluetooth', 'lumen-bluetooth')]):
    n0 = pc.run('grep -c "window mapped" /home/*/.local/state/lumen/lumen.log')[0]
    app(cmd); time.sleep(14); pc.see('lumen-%s-%02d-%s' % (HOW, i + 2, name))
    n1 = pc.run('grep -c "window mapped" /home/*/.local/state/lumen/lumen.log')[0]; check(name + ' opens a window', n1 != n0, pc.run('tail -4 /tmp/apps.log')[0])
pc.key('alt-tab'); time.sleep(3); pc.see('lumen-%s-20-alt-tab' % HOW)
pc.key('meta_l-l'); time.sleep(6); pc.see('lumen-%s-21-win-l' % HOW); pc.key('esc')
print(pc.run('XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 wayland-info 2>&1 | grep -o "interface: .*" | cut -c1-90; tail -c 3000 /tmp/apps.log', 30)[0])
say('at rest:'); time.sleep(20)
print(pc.run('a=$(awk \'{print $14+$15}\' /proc/$(pgrep -x lumen)/stat); sleep 20; b=$(awk \'{print $14+$15}\' /proc/$(pgrep -x lumen)/stat); echo "Lumen used $(( (b-a) * 100 / 2000 ))% of one processor in 20 s at rest"; grep VmRSS /proc/$(pgrep -x lumen)/status; cat /tmp/files.log', 60)[0])
end()
