os.replace('hearth-scratch-programs-blocked.png', 'x-blocked-%d.png' % int(time.time()))
say('WHO-ASKS blocked: ' + ('ASKED ' if pc.shows('is blocked') else 'NOT ASKED ') + pc.words[:160])
say('WHO-ASKS shell saw: ' + pc.run('cat /run/user/1000/hearth-mantel-shell; grep -c DWATCH /usr/share/nimbus/desktop/shell/DeviceWatch.qml; grep -a "DWATCH\\|DeviceWatch" /run/user/1000/nimbus-shell.log | tail -12; tail -5 /run/user/1000/nimbus-shell.log; ls -t /run/user/1000/quickshell/by-pid | head; ps -eo pid,user,etimes,args | grep "udevadm mon\\|quickshell" | grep -v grep')[0].replace('\n', ' | ')[-2400:])
pc.key('esc')
import hashlib
def shot(n):
    pc.picture(n); return hashlib.sha256(open(n + '.png', 'rb').read()).hexdigest()
n = 0
for n in range(60):
    pc.key('meta_l'); time.sleep(1.5); one = shot('f1')
    if n % 4 == 0:
        me('quickshell ipc -p $(cat /run/user/1000/hearth-mantel-shell) call polkit demo', 20); time.sleep(1.2); two = shot('f2'); me('quickshell ipc -p $(cat /run/user/1000/hearth-mantel-shell) call polkit close', 20)
    pc.key('esc'); time.sleep(1.5); three = shot('f3')
    if one == three:
        pc.key('meta_l'); time.sleep(3); four = shot('x-stood-%d' % int(time.time()))
        if four == three:
            t = int(time.time())
            say('WHO-ASKS STOOD STILL at round %d: %s' % (n, pc.words[:100]))
            pc.inside = True; pc.picture('x-inside-%d' % t); say('WHO-ASKS inside: ' + pc.words[:200]); pc.inside = False
            say('WHO-ASKS qemu: ' + open('qemu-programs.log', errors='replace').read()[-1500:].replace('\n', ' | '))
            for c in ('top -b -n 2 -d 2 | tail -25 | cut -c1-90', 'free -m; pgrep -xl "firebox|labwc"', 'p=$(pgrep -o -x quickshell); for t in /proc/$p/task/*; do echo $(cat $t/comm $t/wchan); done', 'time timeout 15 su -s /bin/sh chris -c "XDG_RUNTIME_DIR=/run/user/1000 quickshell ipc -p /usr/share/nimbus/desktop/shell call polkit state"', 'dmesg | tail -15', 'tail -20 /home/chris/.local/share/nimbus/firebox.log', 'tail -12 /home/chris/.local/share/nimbus/session.log', 'tail -10 /run/user/1000/nimbus-shell.log', 'for p in $(pgrep -x firebox; pgrep -x labwc); do cat /proc/$p/wchan; echo; for t in /proc/$p/task/*; do cat $t/comm $t/wchan; echo; done; cat /proc/$p/stack; done', 'mount -t debugfs d /sys/kernel/debug 2>/dev/null; cat /sys/kernel/debug/dri/*/state | head -60; cat /sys/kernel/debug/dri/*/virtio-gpu-irq-fence', 'cat /proc/interrupts | grep -i virtio', 'cat /sys/class/drm/card*-*/dpms /sys/class/drm/card*-*/enabled; cat /proc/loadavg'):
                say('WHO-ASKS stood: %s:: %s' % (c[:30], pc.run(c)[0][-2300:].replace('\n', ' | ')))
            time.sleep(30); say('WHO-ASKS half a minute later: ' + ('still stands' if shot('f4') == four else 'moves again'))
            break
say('WHO-ASKS rounds: %d' % (n + 1))
finish()
